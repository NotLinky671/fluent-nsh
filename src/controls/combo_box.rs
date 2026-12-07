//! The WinUI ComboBox: one chosen item of a closed list, shown in a field
//! that opens the list around the selected item.
//!
//! This is the pick-only ComboBox. `crate::combobox` is the searchable form
//! field over NSH's Combobox; this one follows the WinUI template: a 32 DIP
//! field with the chosen item's text, the chevron in its 38 DIP column, and a
//! flyout of rows with the accent pill on the chosen one.

use nsh_base::{SelectEntry, SelectEvent, SelectItem, SelectValue};
use nsh_core::element::ImageSrc;
use nsh_core::keymap::{Key, Keystroke, Modifiers};
use nsh_core::prelude::*;
use nsh_core::{ClipInset, KeyCapture, KeyEvent};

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
/// `ComboBoxItemPillWidth` and `ComboBoxItemPillHeight`.
const PILL_WIDTH: f32 = 3.0;
const PILL_HEIGHT: f32 = 16.0;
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
/// The popup border between the list's frame and its content.
const DROPDOWN_BORDER: f32 = 1.0;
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

/// How a ComboBox looks: the field's states, the list's rows.
struct Look {
    item_class: String,
    pill_class: SharedString,
}

impl Look {
    fn new(palette: Palette) -> Self {
        // The native list projects its highlighted row into `focus:`.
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
        let item_class = format!(
            "group relative mx-[5px] my-[2px] min-h-[32px] rounded-[3px] text-[14px] \
             text-[{}] hover:bg-[{}] selected:bg-[{}] focus:bg-[{}]! focus:text-[{}]! active:bg-[{}] \
             dark:text-[{}] dark:hover:bg-[{}] dark:selected:bg-[{}] dark:focus:bg-[{}]! \
             dark:focus:text-[{}]! dark:active:bg-[{}] disabled:text-[{}] dark:disabled:text-[{}]",
            palette.ink.light.to_hex(),
            palette.subtle_fill_hover.light.to_hex(),
            palette.subtle_fill_hover.light.to_hex(),
            highlight.light.to_hex(),
            highlight_text.light.to_hex(),
            palette.subtle_fill_pressed.light.to_hex(),
            palette.ink.dark.to_hex(),
            palette.subtle_fill_hover.dark.to_hex(),
            palette.subtle_fill_hover.dark.to_hex(),
            highlight.dark.to_hex(),
            highlight_text.dark.to_hex(),
            palette.subtle_fill_pressed.dark.to_hex(),
            palette.disabled_text.light.to_hex(),
            palette.disabled_text.dark.to_hex(),
        );
        let pill_class = if palette.high_contrast {
            format!(
               "opacity-0 group-selected:opacity-100 group-focus:bg-[{}]! dark:group-focus:bg-[{}]!",
               palette.action_text.light.to_hex(),
               palette.action_text.dark.to_hex(),
            ).into()
        } else {
            "opacity-0 group-selected:opacity-100".into()
        };
        Self {
            item_class,
            pill_class,
        }
    }
}

/// A single-choice ComboBox: `header` names the choice, `placeholder` shows
/// while nothing is chosen, and `items` are the choices by their stable
/// values. The caller owns the value and follows `on_change`.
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
    let look = Look::new(p);
    let items = items.into();
    let value = value.into();
    let disabled = disabled.into();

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
    let pill_class = look.pill_class;

    let field = nsh_base::select()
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
                .border_color(p.flyout_edge())
                .rounded(px(DROPDOWN_RADIUS))
                .px(px(0.0))
                .py(px(DROPDOWN_PAD_Y))
                .style_with(move |s| match motion.frame.get() {
                    OpenFrame::Clipped(clip) => s.clip_path(clip).shadow_none(),
                    OpenFrame::Shadow(opacity) => p.theme_shadow_with_opacity(s, 32.0, opacity),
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
        .item_class(look.item_class)
        .render_item(move |entry: &SelectEntry| {
            view()
                .relative()
                .flex()
                .flex_row()
                .items_center()
                .h(px(TRIGGER_HEIGHT))
                .w_full()
                .pl(px(11.0))
                .pr(px(11.0))
                .child(
                    view()
                        .absolute()
                        .left(px(1.0))
                        .top(px(8.0))
                        .w(px(PILL_WIDTH))
                        .h(px(PILL_HEIGHT))
                        .rounded(px(1.5))
                        .bg(p.action)
                        .app_class(pill_class.clone())
                        .accessibility_elements_hidden(true),
                )
                .child(text(entry.title.clone()).truncate())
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
                        .flex_grow(1.0)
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
                            .truncate()
                            .text_size(px(14.0))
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
                            svg(ImageSrc::svg_markup(crate::controls::CHEVRON_DOWN_ICON))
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
        );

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
