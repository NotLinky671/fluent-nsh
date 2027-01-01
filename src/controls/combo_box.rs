//! The WinUI ComboBox: one chosen item of a closed list, shown in a field
//! that opens the list around the selected item.
//!
//! This pick-only ComboBox follows the WinUI template: a 32 DIP
//! field with the chosen item's text, the chevron in its 38 DIP column, and a
//! flyout of rows with the accent pill on the chosen one.

use nsh_base::{SelectEntry, SelectEvent, SelectItem, SelectValue};
use nsh_core::element::ImageSrc;
use nsh_core::keymap::{Key, Keystroke, Modifiers};
use nsh_core::prelude::*;
use nsh_core::{ClipInset, KeyCapture, KeyEvent, MouseEvent};

use super::drop_down_chevron::CHEVRON_DOWN_ICON;
use super::selection_pill as pill;
use crate::theme::{FluentTheme, Palette};

/// `ComboBoxThemeMinWidth`.
const MIN_WIDTH: f32 = 64.0;
/// `ComboBoxMinHeight`.
const TRIGGER_HEIGHT: f32 = 32.0;
/// `ControlCornerRadius`.
const TRIGGER_RADIUS: f32 = 4.0;
/// `OverlayCornerRadius`.
const DROPDOWN_RADIUS: f32 = 8.0;
/// The column the chevron sits in.
const CHEVRON_COLUMN: f32 = 38.0;
const CHEVRON_SIZE: f32 = 12.0;
/// WinUI's `MaxDropDownHeight`, used as the limit for the scrollable rows only.
const MAX_ROWS_HEIGHT: f32 = 504.0;
/// The row's outer gap (`ComboBoxItem`'s `Margin="5,2,5,2"` top and bottom).
const ROW_MARGIN_Y: f32 = 2.0;
/// One row plus its margins.
const ROW_PITCH: f32 = TRIGGER_HEIGHT + 2.0 * ROW_MARGIN_Y;
/// Decorative inset on the popup, outside the scrollable rows.
const DROPDOWN_PAD_Y: f32 = 4.0;
/// The first row's centre below the popup's inner border.
const ROW_CENTRE: f32 = DROPDOWN_PAD_Y + ROW_MARGIN_Y + TRIGGER_HEIGHT / 2.0;
/// `ComboBoxDropdownBorderThickness`, on all four sides.
const DROPDOWN_BORDER: f32 = 1.0;
/// `SurfaceStrokeColorFlyoutBrush` (#0F000000 / #33000000) over the standard
/// window base (#F3F3F3 / #202020). WinUI's `InnerBorderEdge` leaves the
/// popup fill out of that blend, while NSH paints its border over its fill.
const DROPDOWN_STROKE: AdaptiveColor = AdaptiveColor::rgb(0xe5e5e5, 0x1a1a1a);
const DROPDOWN_FRAME_HEIGHT: f32 = 2.0 * (DROPDOWN_BORDER + DROPDOWN_PAD_Y);
const DROPDOWN_MARGIN: f32 = 8.0;

fn rows_height() -> f32 {
    if !is_desktop() {
        return MAX_ROWS_HEIGHT;
    }
    let safe = safe_area();
    (window().height.0 - safe.top.0 - safe.bottom.0 - 2.0 * DROPDOWN_MARGIN - DROPDOWN_FRAME_HEIGHT)
        .clamp(0.0, MAX_ROWS_HEIGHT)
}
/// WinUI `SplitOpenThemeAnimation::s_OpenDuration`.
const SPLIT_OPEN_MS: f32 = 250.0;
/// Fade in only the elevation shadow after the list has fully opened.
const SHADOW_FADE_MS: f32 = 160.0;

#[derive(Clone, Copy, PartialEq)]
enum OpenFrame {
    Clipped(ClipInset),
    Shadow(f32),
}

struct SplitOpen {
    height: f32,
    centre: f32,
}

impl SplitOpen {
    fn for_rows(rows: usize, chosen_index: usize, viewport: f32) -> Self {
        let height = DROPDOWN_FRAME_HEIGHT + (ROW_PITCH * rows as f32).min(viewport);
        let first_centre = DROPDOWN_BORDER + ROW_CENTRE;
        // Select scrolls an initially offscreen choice to the viewport's
        // bottom edge. Use that edge rather than a centre in hidden content.
        let centre = (first_centre + ROW_PITCH * chosen_index as f32)
            .min((height - first_centre).max(first_centre))
            .min(height);
        Self { height, centre }
    }

    fn initial_radius(&self) -> f32 {
        // SplitOpenThemeAnimation::CreateTimelines: default ClosedLength is
        // half of OpenedLength, enlarged for off-centre pivots.
        (self.height / 4.0).max((self.centre - self.height / 2.0).abs())
    }

    fn final_radius(&self) -> f32 {
        self.centre.max(self.height - self.centre)
    }

    fn clip_at(&self, elapsed_ms: f32) -> Option<ClipInset> {
        if elapsed_ms >= SPLIT_OPEN_MS {
            return None;
        }
        // WinUI's cubic-bezier(0,0,0,1): solve x = t³, then y = 3t² − 2t³.
        let t = (elapsed_ms / SPLIT_OPEN_MS).cbrt();
        let progress = t * t * (3.0 - 2.0 * t);
        let start = self.initial_radius();
        Some(self.clip(start + (self.final_radius() - start) * progress))
    }

    fn frame_at(&self, elapsed_ms: f32, fade_shadow: bool) -> OpenFrame {
        if let Some(clip) = self.clip_at(elapsed_ms) {
            return OpenFrame::Clipped(clip);
        }
        if !fade_shadow {
            return OpenFrame::Shadow(1.0);
        }
        let t = ((elapsed_ms - SPLIT_OPEN_MS) / SHADOW_FADE_MS).min(1.0);
        // Ease in and out without changing the shadow geometry or the list's opacity.
        OpenFrame::Shadow(t * t * (3.0 - 2.0 * t))
    }

    fn clip(&self, radius: f32) -> ClipInset {
        // One radius moves both edges the same distance, even off centre.
        let mut clip = ClipInset::new()
            .top(px(self.centre - radius))
            .bottom(px(-self.centre - radius));
        // The lower edge is centre + radius in popup coordinates, not an
        // offset from the estimated height; resolve against the actual box.
        clip.fractions.bottom = Percentage(1.0);
        clip
    }
}

#[derive(Clone, Copy)]
struct SplitMotion {
    frame: Signal<OpenFrame>,
    task: Stored<Option<Spawned<()>>>,
    owner: Owner,
}

impl SplitMotion {
    fn new() -> Self {
        Self {
            frame: signal(OpenFrame::Shadow(1.0)),
            task: stored(None),
            owner: Owner::current(),
        }
    }

    fn play(self, split: Option<SplitOpen>, fade_shadow: bool) {
        self.cancel();
        let Some(split) = split else {
            self.frame.set(OpenFrame::Shadow(1.0));
            return;
        };
        // Seed the reveal before Select mounts; both phases use the same clock.
        self.frame.set(split.frame_at(0.0, fade_shadow));
        let task = self.owner.run(|| {
            spawn(async move {
                let start = next_frame().await;
                loop {
                    let now = next_frame().await;
                    let frame = split.frame_at((now - start).as_secs_f32() * 1_000.0, fade_shadow);
                    self.frame.set(frame);
                    if matches!(frame, OpenFrame::Shadow(1.0)) {
                        break;
                    }
                }
            })
        });
        self.task.replace(Some(task));
    }

    fn finish(self) {
        self.cancel();
        self.frame.set(OpenFrame::Shadow(1.0));
    }

    fn cancel(self) {
        if let Some(task) = self.task.replace(None) {
            task.cancel();
        }
    }
}

/// Row styles for real hover, with optional projected focus for the active row.
struct RowLook {
    row: SharedString,
    pill: SharedString,
}

impl RowLook {
    fn new(palette: Palette, project_focus: bool) -> Self {
        use std::fmt::Write as _;

        let highlight = if palette.high_contrast {
            palette.action
        } else {
            palette.subtle_fill_hover
        };
        let highlight_text = if palette.high_contrast {
            palette.action_text
        } else {
            palette.ink
        };
        let mut row = format!(
            "group-selected:bg-[{}] dark:group-selected:bg-[{}] \
             group-active:bg-[{}] dark:group-active:bg-[{}]",
            palette.subtle_fill_hover.light.to_hex(),
            palette.subtle_fill_hover.dark.to_hex(),
            palette.subtle_fill_pressed.light.to_hex(),
            palette.subtle_fill_pressed.dark.to_hex(),
        );
        let mut pill = String::from("opacity-0 group-selected:opacity-100");
        for state in ["hover", "focus"]
            .into_iter()
            .take(if project_focus { 2 } else { 1 })
        {
            let _ = write!(
                row,
                " group-{state}:bg-[{}]! dark:group-{state}:bg-[{}]! \
                 group-{state}:text-[{}]! dark:group-{state}:text-[{}]!",
                highlight.light.to_hex(),
                highlight.dark.to_hex(),
                highlight_text.light.to_hex(),
                highlight_text.dark.to_hex(),
            );
            if palette.high_contrast {
                let _ = write!(
                    pill,
                    " group-{state}:bg-[{}]! dark:group-{state}:bg-[{}]!",
                    palette.action_text.light.to_hex(),
                    palette.action_text.dark.to_hex(),
                );
            }
        }
        Self {
            row: row.into(),
            pill: pill.into(),
        }
    }
}

/// The field itself, without the header row above it: a ColorPicker's
/// representation combo box has no header.
pub(super) fn combo_box_field(
    header: &'static str,
    placeholder: &'static str,
    items: impl Into<Prop<Vec<SelectItem>>>,
    value: impl Into<Prop<Option<SharedString>>>,
    disabled: Prop<bool>,
    on_change: impl Fn(SharedString) + 'static,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let p = theme.palette;
    let pointer_look = RowLook::new(p, false);
    let keyboard_look = RowLook::new(p, true);
    // NSH keeps the row last picked by pointer movement active after it
    // leaves. Only that row must use real hover instead of projected focus.
    let pointer_row = signal(None::<u32>);
    let last_pointer = stored(None);
    let items = items.into();
    let value = value.into();
    let chosen_title = computed(move || {
        let chosen = value.get()?;
        items
            .get()
            .into_iter()
            .find(|item| item.value == chosen)
            .map(|item| item.title)
    });
    let has_value = computed(move || chosen_title.get().is_some());

    let open = signal(false);
    let motion = SplitMotion::new();
    let change_open = move |next| {
        let next = next && !disabled.get_untracked();
        if next == open.get_untracked() {
            return;
        }
        if next {
            // Group headers have their own heights. NSH can place those rows
            // using actual layout; only estimate the reveal for flat lists.
            let split = (is_desktop() && !theme.reduced_motion())
                .then(|| {
                    items.with_untracked(|items| {
                        if items.is_empty() || items.iter().any(|item| item.group.is_some()) {
                            return None;
                        }
                        let chosen = value
                            .get_untracked()
                            .and_then(|value| items.iter().position(|item| item.value == value));
                        Some(SplitOpen::for_rows(
                            items.len(),
                            chosen.unwrap_or(0),
                            rows_height(),
                        ))
                    })
                })
                .flatten();
            motion.play(split, !p.high_contrast);
        } else {
            motion.cancel();
            pointer_row.set(None);
            last_pointer.replace(None);
        }
        open.set(next);
    };
    effect(move || {
        if disabled.get() {
            change_open(false);
        }
    });
    effect(move || {
        if theme.reduced_motion() {
            motion.finish();
        }
    });
    nsh_base::select()
        .items(items)
        .value(move || SelectValue::from(value.get()))
        .disabled(disabled)
        .open(move || Some(open.get() && !disabled.get()))
        .accessibility_label(header)
        .placeholder(placeholder)
        // Align the actual selected row, including group headers and any
        // initial list scroll. Without a selection, open beside the field.
        .cover(Some(true))
        .offset(px(4.0))
        .margin(px(DROPDOWN_MARGIN))
        .popup_style(move |s| {
            s.bg(p.surface)
                .border(px(DROPDOWN_BORDER))
                .border_color(if p.high_contrast {
                    p.flyout_edge()
                } else {
                    DROPDOWN_STROKE
                })
                .rounded(px(DROPDOWN_RADIUS))
                .px(px(0.0))
                .py(px(DROPDOWN_PAD_Y))
                .style_with(move |s| {
                    // Keep the same native popup bounds across the reveal and fade.
                    let (s, opacity) = match motion.frame.get() {
                        OpenFrame::Clipped(clip) => (s.clip_path(clip), 0.0),
                        OpenFrame::Shadow(opacity) => (s, opacity),
                    };
                    p.theme_shadow_with_opacity(s, 32.0, opacity)
                })
        })
        .on_open_change(move |event: &SelectEvent| {
            if let SelectEvent::OpenChange(next, _) = event {
                change_open(*next);
            }
        })
        // No ending style: closing unmounts the Select popup immediately,
        // including if dismissed during its opening animation.
        // Keep full rows within the viewport; the decorative inset above
        // must not become scroll overflow when the rows themselves fit.
        .list_style(|s| s.style_with(|s| s.max_h(px(rows_height()))))
        .item_class(format!(
            "group relative mx-[5px] my-[2px] min-h-[32px] text-[14px] \
             text-[{}] dark:text-[{}] disabled:text-[{}] dark:disabled:text-[{}]",
            p.ink.light.to_hex(),
            p.ink.dark.to_hex(),
            p.disabled_text.light.to_hex(),
            p.disabled_text.dark.to_hex(),
        ))
        .render_item(move |entry: &SelectEntry| {
            let index = entry.index;
            let item_disabled = entry.disabled;
            let choice = entry.value.clone();
            let selected = computed(move || {
                !item_disabled && !disabled.get() && value.with(|v| v.as_ref() == Some(&choice))
            });
            let pill_pressed = signal(false);
            let by_pointer = computed(move || pointer_row.get() == Some(index));
            let (pointer_fill, keyboard_fill) =
                (pointer_look.row.clone(), keyboard_look.row.clone());
            let (pointer_pill, keyboard_pill) =
                (pointer_look.pill.clone(), keyboard_look.pill.clone());
            view()
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .h(px(TRIGGER_HEIGHT))
                .w_full()
                .rounded(px(3.0))
                .pl(px(11.0))
                .pr(px(11.0))
                .app_class(move || {
                    Some(if by_pointer.get() {
                        pointer_fill.clone()
                    } else {
                        keyboard_fill.clone()
                    })
                })
                .on_mouse_move(move |event: &MouseEvent| {
                    if event.pressed_button.is_none()
                        && last_pointer.replace(Some(event.page_position))
                            != Some(event.page_position)
                        && !item_disabled
                    {
                        pointer_row.set(Some(index));
                    }
                })
                .child(
                    view()
                        .absolute()
                        .left(px(pill::LEFT))
                        .top(px(pill::TOP))
                        .w(px(pill::WIDTH))
                        .h(px(pill::HEIGHT))
                        .rounded(px(pill::RADIUS))
                        .origin_center()
                        .scale_y(move || {
                            if selected.get() && pill_pressed.get() {
                                pill::PRESSED_SCALE
                            } else {
                                1.0
                            }
                        })
                        .transition_transform()
                        .duration(move || {
                            if theme.reduced_motion() {
                                0.0
                            } else {
                                pill::PRESS_MS
                            }
                        })
                        .ease_bezier(0.0, 0.0, 0.0, 1.0)
                        .bg(p.action)
                        .app_class(move || {
                            Some(if by_pointer.get() {
                                pointer_pill.clone()
                            } else {
                                keyboard_pill.clone()
                            })
                        })
                        .accessibility_elements_hidden(true),
                )
                .child(text(entry.title.clone()).flex_1().min_w(px(0.0)).truncate())
                // NSH commits rows on desktop pointer-down. The selected
                // row can close on release since its value is already set.
                .child(
                    view()
                        .absolute()
                        .inset_0()
                        .pointer_events(move || {
                            if is_desktop() && selected.get() {
                                PointerEvents::Auto
                            } else {
                                PointerEvents::None
                            }
                        })
                        .accessibility_elements_hidden(true)
                        .on_press_down(move || pill_pressed.set(true))
                        .on_mouse_leave(move |_: &MouseEvent| pill_pressed.set(false))
                        .on_press_up(move || pill_pressed.set(false))
                        .on_press(move || {
                            if selected.get_untracked() {
                                change_open(false);
                            }
                        }),
                )
        })
        .on_change(move |choice: &Option<SharedString>| {
            if !disabled.get_untracked()
                && let Some(choice) = choice.clone()
            {
                on_change(choice);
            }
        })
        .trigger(
            view()
                .group()
                .capture_keys(KeyCapture::keys([Keystroke {
                    key: Key::Down,
                    modifiers: Modifiers {
                        alt: true,
                        ..Modifiers::default()
                    },
                }]))
                .on_key_down(move |event: &KeyEvent| {
                    if event.default_prevented
                        && !event.repeat
                        && event.key.as_str() == "ArrowDown"
                        && event.modifiers.alt
                    {
                        change_open(!open.get_untracked());
                    }
                })
                .on_key_up(move |event: &KeyEvent| {
                    // NSH handles navigation before raw key-down listeners.
                    // Release also covers navigation landing on the same row.
                    let key = event.key.as_str();
                    if open.get_untracked()
                        && event.modifiers == Modifiers::default()
                        && (matches!(
                            key,
                            "ArrowUp" | "ArrowDown" | "Home" | "End" | "PageUp" | "PageDown"
                        ) || matches!(key.as_bytes(), [key] if key.is_ascii_alphanumeric()))
                    {
                        pointer_row.set(None);
                    }
                })
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .min_w(px(MIN_WIDTH))
                .h(px(TRIGGER_HEIGHT))
                .rounded(px(TRIGGER_RADIUS))
                .border(px(1.0))
                .border_color(p.border)
                .border_t_color(move || {
                    if p.high_contrast {
                        p.ink
                    } else {
                        Palette::CONTROL_EDGE
                    }
                })
                .border_b_color(move || {
                    if p.high_contrast {
                        p.ink
                    } else {
                        Palette::CONTROL_EDGE_STRONG
                    }
                })
                .bg(move || {
                    if disabled.get() {
                        p.control_fill_disabled
                    } else {
                        p.control_fill
                    }
                })
                .hover(move |s| {
                    if disabled.get_untracked() {
                        s
                    } else {
                        s.bg(p.control_fill_hover)
                    }
                })
                .active(move |s| {
                    if disabled.get_untracked() {
                        s
                    } else {
                        s.bg(p.control_fill_pressed)
                    }
                })
                // WinUI draws its focus at `FocusStrokeColorOuter` 4 DIP
                // outside the field, 7 DIP round; the field's own border stays.
                .child(
                    view()
                        .absolute()
                        .inset(px(-4.0))
                        .rounded(px(7.0))
                        .border(px(2.0))
                        .border_color(p.focus)
                        .opacity(0.0)
                        .app_class("group-focus-visible:opacity-100")
                        .pointer_events(PointerEvents::None)
                        .accessibility_elements_hidden(true),
                )
                .child(
                    view()
                        .flex_1()
                        .min_w(px(0.0))
                        .h(px(TRIGGER_HEIGHT))
                        .flex()
                        .items_center()
                        .pl(px(12.0))
                        .child(
                            text(move || {
                                chosen_title
                                    .get()
                                    .map(|title| title.to_string())
                                    .unwrap_or_else(|| placeholder.to_string())
                            })
                            .flex_1()
                            .min_w(px(0.0))
                            .truncate()
                            .text_size(px(14.0))
                            // Match the header's line box so the single-line clip
                            // leaves room below the baseline for g, p and y.
                            .line_height(px(20.0))
                            .text_color(move || {
                                if disabled.get() {
                                    p.disabled_text
                                } else if !has_value.get() {
                                    p.muted
                                } else {
                                    p.ink
                                }
                            }),
                        ),
                )
                .child(
                    view()
                        .w(px(CHEVRON_COLUMN))
                        .flex_none()
                        .h_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            svg(ImageSrc::svg_markup(CHEVRON_DOWN_ICON))
                                .size(px(CHEVRON_SIZE))
                                .text_color(move || {
                                    if disabled.get() {
                                        p.disabled_text
                                    } else if p.high_contrast {
                                        p.ink
                                    } else {
                                        p.muted
                                    }
                                })
                                .accessibility_elements_hidden(true),
                        ),
                ),
        )
}

/// A single-choice ComboBox: `header` names the choice, `placeholder` shows
/// while nothing is chosen, and `items` are the choices by their stable
/// values. The caller owns the value and follows `on_change`.
/// Typing locates a row; it does not edit a query. For free text with suggestions,
/// see [`crate::controls::fluent_auto_suggest_box`].
///
/// ```no_run
/// use fluent_nsh::controls::fluent_combo_box;
/// use nsh_base::SelectItem;
/// use nsh_core::prelude::*;
/// # fn picker() -> impl IntoElement {
/// let selected = signal(None::<SharedString>);
/// let items = vec![SelectItem::new("navy", "Navy blue")];
/// fluent_combo_box("Color", "Pick a color", items, selected,
///     false, move |value| selected.set(Some(value)))
/// # }
/// ```
pub fn fluent_combo_box(
    header: &'static str,
    placeholder: &'static str,
    items: impl Into<Prop<Vec<SelectItem>>>,
    value: impl Into<Prop<Option<SharedString>>>,
    disabled: impl Into<Prop<bool>>,
    on_change: impl Fn(SharedString) + 'static,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let p = theme.palette;
    let disabled: Prop<bool> = disabled.into();
    let field = combo_box_field(header, placeholder, items, value, disabled, on_change);
    view()
        .flex_col()
        .gap(px(4.0))
        .w_full()
        .child(
            text(header)
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(move || {
                    if disabled.get() {
                        p.disabled_text
                    } else {
                        p.ink
                    }
                }),
        )
        .child(field)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[component]
    fn Descenders() -> impl IntoElement {
        view().children(
            [
                (94., "SelectionMode", "Single"),
                (208., "CalendarIdentifier", "GregorianCalendar"),
                (208., "Language", "English"),
            ]
            .map(|(width, header, label)| {
                view().w(px(width)).child(fluent_combo_box(
                    header,
                    "",
                    vec![SelectItem::new(label, label)],
                    signal(Some(SharedString::from(label))),
                    false,
                    |_| {},
                ))
            }),
        )
    }

    #[component]
    fn LongTitle() -> impl IntoElement {
        const TITLE: &str = "SystemControlBackgroundChromeMediumLowBrush";
        view().w(px(196.0)).child(fluent_combo_box(
            "PaneBackground",
            "",
            vec![SelectItem::new(TITLE, TITLE)],
            signal(Some(SharedString::from(TITLE))),
            false,
            |_| {},
        ))
    }

    #[test]
    fn long_title_truncates_inside_the_trigger() {
        use nsh_core::{Core, MountItem, Points, Size, element::Root};
        #[cfg(windows)]
        let engine = nsh_platform_windows::DWriteTextEngine::default();
        #[cfg(not(windows))]
        let engine = nsh_core::ApproxTextEngine;
        let mut core = Core::new(
            engine,
            Size {
                width: Points(360.),
                height: Points(400.),
            },
        );
        core.mount_root(&Root::new::<LongTitle>(|| ()));
        let batch = core.commit().unwrap();
        let content = batch
            .items
            .iter()
            .find_map(|item| match item {
                MountItem::Text { text, content, .. }
                    if text.text == "SystemControlBackgroundChromeMediumLowBrush" =>
                {
                    Some(content)
                }
                _ => None,
            })
            .expect("missing the selected title");
        // A 196 DIP field leaves room for the title beside the borders, the
        // 12 DIP inset and the 38 DIP chevron column.
        assert!(content.size.width.0 > 0.0);
        assert!(
            content.size.width.0 <= 146.0,
            "title measured {} DIP wide inside a 196 DIP field",
            content.size.width.0
        );
    }

    #[test]
    fn trigger_reserves_a_full_line_for_descenders() {
        use nsh_core::{Core, MountItem, Points, Size, element::Root};
        #[cfg(windows)]
        let engine = nsh_platform_windows::DWriteTextEngine::default();
        #[cfg(not(windows))]
        let engine = nsh_core::ApproxTextEngine;
        let mut core = Core::new(
            engine,
            Size {
                width: Points(360.),
                height: Points(400.),
            },
        );
        core.mount_root(&Root::new::<Descenders>(|| ()));
        let batch = core.commit().unwrap();
        for name in ["Language", "Single", "GregorianCalendar", "English"] {
            let content = batch
                .items
                .iter()
                .find_map(|item| match item {
                    MountItem::Text { text, content, .. } if text.text == name => Some(content),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing text {name}"));
            assert_eq!(content.size.height.0, 20., "{name}");
        }
    }

    fn clip_edges(split: &SplitOpen, radius: f32, height: f32) -> (f32, f32) {
        let (clip, _) = split.clip(radius).resolve(size(px(200.0), px(height)));
        (clip.origin.y.0, clip.origin.y.0 + clip.size.height.0)
    }

    #[test]
    fn split_opens_at_winui_band_and_expands_equally_on_both_sides() {
        let split = SplitOpen::for_rows(4, 0, MAX_ROWS_HEIGHT);
        assert_eq!(split.height, 154.0);
        assert_eq!(split.centre, 23.0);
        let start = split.initial_radius();
        let end = split.final_radius();
        assert_eq!(clip_edges(&split, start, split.height), (-31.0, 77.0));
        let mid = clip_edges(&split, (start + end) / 2.0, split.height);
        let rest = clip_edges(&split, end, split.height);
        assert_eq!(mid.0 + mid.1, 2.0 * split.centre);
        assert_eq!(rest.0 + rest.1, 2.0 * split.centre);
        assert_eq!(rest.1, split.height);
        assert!(rest.0 < 0.0);

        // A viewport shortened by the overlay still resolves around the
        // same pivot instead of shifting the clip's lower edge upwards.
        assert_eq!(clip_edges(&split, start, 120.0), (-31.0, 77.0));
    }

    #[test]
    fn split_reaches_the_far_edge_at_the_250_ms_shadow_handoff() {
        for chosen_index in [0, 2, 4] {
            let split = SplitOpen::for_rows(5, chosen_index, MAX_ROWS_HEIGHT);
            let remaining = |ms| {
                let (clip, _) = split
                    .clip_at(ms)
                    .expect("the popup should still be clipped without a shadow")
                    .resolve(size(px(200.0), px(split.height)));
                let top = clip.origin.y.0.max(0.0);
                let bottom = (clip.origin.y.0 + clip.size.height.0).min(split.height);
                split.height - (bottom - top)
            };
            assert!(remaining(0.0) > remaining(125.0));
            assert!(remaining(125.0) > remaining(249.0));
            assert!(remaining(249.0) > 0.0);
            assert!(split.clip_at(250.0).is_none());
        }
    }

    #[test]
    fn shadow_fades_only_after_the_split_reveal() {
        let split = SplitOpen::for_rows(6, 2, MAX_ROWS_HEIGHT);
        let fade = |ms| match split.frame_at(ms, true) {
            OpenFrame::Shadow(opacity) => opacity,
            OpenFrame::Clipped(_) => panic!("the fully open list should not be clipped"),
        };
        assert!(matches!(split.frame_at(249.0, true), OpenFrame::Clipped(_)));
        assert_eq!(fade(250.0), 0.0);
        assert!(fade(290.0) > 0.0 && fade(290.0) < 0.5);
        assert_eq!(fade(330.0), 0.5);
        assert!(fade(370.0) > 0.5 && fade(370.0) < 1.0);
        assert_eq!(fade(410.0), 1.0);
        assert_eq!(fade(500.0), 1.0);
        assert!(matches!(
            split.frame_at(250.0, false),
            OpenFrame::Shadow(1.0)
        ));
    }

    #[test]
    fn split_uses_half_height_for_a_central_choice_and_bounds_scrolled_choices() {
        let central = SplitOpen::for_rows(5, 2, MAX_ROWS_HEIGHT);
        assert_eq!(central.centre, central.height / 2.0);
        assert_eq!(central.initial_radius(), central.height / 4.0);

        let last = SplitOpen::for_rows(4, 3, MAX_ROWS_HEIGHT);
        assert_eq!(
            clip_edges(&last, last.initial_radius(), last.height),
            (77.0, 185.0)
        );

        let full = SplitOpen::for_rows(14, 13, MAX_ROWS_HEIGHT);
        assert_eq!(
            full.height,
            14.0 * ROW_PITCH + 2.0 * (DROPDOWN_BORDER + DROPDOWN_PAD_Y)
        );
        assert_eq!(full.centre, DROPDOWN_BORDER + ROW_CENTRE + 13.0 * ROW_PITCH);

        let scrolled = SplitOpen::for_rows(30, 29, MAX_ROWS_HEIGHT);
        assert_eq!(scrolled.height, full.height);
        assert_eq!(scrolled.centre, full.centre);
    }
}
