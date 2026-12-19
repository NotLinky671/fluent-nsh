//! The WinUI AutoSuggestBox: an editable field whose suggestions follow the
//! text the caller filters, with an optional query button.
//!
//! The control owns what WinUI owns: the 32 DIP field, the flyout anchored
//! under it, the highlighted suggestion, and the text the field shows after a
//! suggestion is chosen. The caller owns the list: it filters `suggestions`
//! from `on_text_change`, and decides what a submitted query does. This keeps
//! the control usable for both WinUI Gallery examples: cats shown in a basic
//! field, and control names shown in a search field.

use std::collections::HashMap;
use std::rc::Rc;

use nsh_core::element::{ImageSrc, input, text as text_label};
use nsh_core::keymap::When;
use nsh_core::prelude::*;

use crate::icons::{IconStyle, icon_variant};
use crate::theme::{FluentTheme, Palette};

use super::selection_pill as pill;

/// `TextControlThemeMinWidth`.
const MIN_WIDTH: f32 = 64.0;
/// `TextControlThemeMinHeight`.
const FIELD_HEIGHT: f32 = 32.0;
/// `ControlCornerRadius`.
const FIELD_RADIUS: f32 = 4.0;
const FIELD_BORDER: f32 = 1.0;
/// `OverlayCornerRadius`.
const FLYOUT_RADIUS: f32 = 8.0;
/// `AutoSuggestListMaxHeight`.
const MAX_LIST_HEIGHT: f32 = 374.0;
/// The query and clear buttons are 32 DIP columns in the TextBox template.
const BUTTON_COLUMN: f32 = 32.0;
/// `AutoSuggestBoxRightButtonMargin`.
const RIGHT_MARGIN: f32 = 4.0;
/// The query button's left margin separates it from the clear button column.
const QUERY_LEFT_MARGIN: f32 = 2.0;
const HELPER_BUTTON_GROUP: &str = "auto-suggest-helper-button";
/// The glyph in the query and clear buttons.
const GLYPH_SIZE: f32 = 12.0;
/// One row of the suggestion list.
#[derive(Clone, Debug, PartialEq)]
pub struct AutoSuggestItem {
    /// The text put in the field when the row is chosen.
    pub text: SharedString,
    /// An optional second line under the text.
    pub description: Option<SharedString>,
    /// An optional 20 DIP leading icon.
    pub icon: Option<ImageSrc>,
    /// A row that is shown but cannot be chosen, such as "No results found".
    pub disabled: bool,
}

impl AutoSuggestItem {
    /// A choosable row with only its text.
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            description: None,
            icon: None,
            disabled: false,
        }
    }

    /// Adds the second line.
    pub fn with_description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Adds the leading icon.
    pub fn with_icon(mut self, icon: ImageSrc) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Shows the row without letting the user choose it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// State modifiers for an AutoSuggestBox.
#[derive(Default)]
pub struct AutoSuggestBoxOptions {
    /// The label above the field; empty hides it.
    pub header: &'static str,
    /// The placeholder shown while the field is empty.
    pub placeholder: &'static str,
    /// The icon of the trailing query button; without one the button is hidden.
    pub query_icon: Option<ImageSrc>,
    /// Disable the field and its buttons.
    pub disabled: Prop<bool>,
}

impl AutoSuggestBoxOptions {
    /// Options for a field with a label and placeholder, without a query icon.
    pub fn new(header: &'static str, placeholder: &'static str) -> Self {
        Self {
            header,
            placeholder,
            ..Self::default()
        }
    }
}

/// What a submitted query carries.
#[derive(Clone, Debug, PartialEq)]
pub struct AutoSuggestSubmission {
    /// The text in the field when the query was submitted.
    pub text: SharedString,
    /// The suggestion that was chosen, if the submission came from one.
    pub chosen: Option<SharedString>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct SuggestionKey {
    text: SharedString,
    occurrence: usize,
}

#[derive(Clone, PartialEq)]
struct SuggestionRow {
    key: SuggestionKey,
    item: AutoSuggestItem,
}

fn suggestion_rows(items: &[AutoSuggestItem]) -> Vec<SuggestionRow> {
    let mut occurrences = HashMap::new();
    items
        .iter()
        .map(|item| {
            let occurrence = occurrences.entry(&item.text).or_insert(0);
            let key = SuggestionKey {
                text: item.text.clone(),
                occurrence: *occurrence,
            };
            *occurrence += 1;
            SuggestionRow {
                key,
                item: item.clone(),
            }
        })
        .collect()
}

fn enabled_index(rows: &[SuggestionRow], key: &SuggestionKey) -> Option<usize> {
    rows.iter()
        .position(|row| &row.key == key && !row.item.disabled)
}

/// An AutoSuggestBox whose suggestions are filtered by the caller.
///
/// `text` is the field's text: the control updates it as the user types and
/// after a suggestion is chosen. `on_text_change` is called for user edits
/// only (not for the text a chosen suggestion writes), so the caller can
/// update `suggestions` without a feedback loop. `on_suggestion_chosen` fires
/// when a row is highlighted with the arrow keys or chosen with a pointer.
/// `on_query_submitted` fires on Enter, the query button, or activation of a
/// suggestion. It carries the suggestion when one was committed.
pub fn fluent_auto_suggest_box(
    text: Signal<String>,
    suggestions: impl Into<Prop<Vec<AutoSuggestItem>>>,
    options: AutoSuggestBoxOptions,
    on_text_change: impl Fn(SharedString) + 'static,
    on_suggestion_chosen: impl Fn(SharedString) + 'static,
    on_query_submitted: impl Fn(AutoSuggestSubmission) + 'static,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let p = theme.palette;
    let pill_anim_ms = if theme.reduced_motion() {
        0.0
    } else {
        pill::PRESS_MS
    };
    let suggestions = suggestions.into();
    let rows = computed(move || suggestions.with(|items| suggestion_rows(items)));
    let AutoSuggestBoxOptions {
        header,
        placeholder,
        query_icon,
        ..
    } = options;
    let disabled = options.disabled;

    let open = signal(false);
    let active = signal(None::<SuggestionKey>);
    let pressed_row = signal(None::<SuggestionKey>);
    let focused = signal(false);
    let anchor = element_ref();
    let field_anchor = element_ref();
    let row_refs: Stored<HashMap<SuggestionKey, ElementRef>> = stored(HashMap::new());
    let field_width = signal(0.0);
    let close = move || {
        open.set(false);
        active.set(None);
        pressed_row.set(None);
    };

    effect(move || {
        if disabled.get() {
            close();
        } else if open.get() {
            rows.with(|rows| {
                if rows.is_empty() {
                    close();
                    return;
                }
                if let Some(key) = active.get()
                    && enabled_index(rows, &key).is_none()
                {
                    active.set(None);
                }
                if let Some(key) = pressed_row.get()
                    && enabled_index(rows, &key).is_none()
                {
                    pressed_row.set(None);
                    if !focused.get_untracked() {
                        close();
                    }
                }
            });
        }
    });

    // A chosen suggestion writes the text itself. NSH reports the text a
    // native editor receives, so remember what was written and ignore that
    // one report instead of filtering the caller's data again.
    let expected = stored(None::<String>);

    let on_text_change = Rc::new(on_text_change);
    let on_suggestion_chosen = Rc::new(on_suggestion_chosen);
    let on_query_submitted = Rc::new(on_query_submitted);

    let apply_text = {
        Rc::new(move |value: SharedString| {
            expected.replace(Some(value.to_string()));
            text.set(value.to_string());
            after_answer(move || anchor.set_selection(u32::MAX, u32::MAX));
        })
    };

    let submit = {
        let apply_text = apply_text.clone();
        let on_suggestion_chosen = on_suggestion_chosen.clone();
        Rc::new(move |chosen: Option<SharedString>| {
            if disabled.get_untracked() {
                return;
            }
            close();
            if let Some(chosen) = &chosen {
                apply_text(chosen.clone());
                on_suggestion_chosen(chosen.clone());
            }
            on_query_submitted(AutoSuggestSubmission {
                text: text.get_untracked().into(),
                chosen,
            });
        })
    };

    let choose = {
        let submit = submit.clone();
        Rc::new(move |key: &SuggestionKey| {
            if !open.get_untracked()
                || disabled.get_untracked()
                || rows.with_untracked(|rows| enabled_index(rows, key).is_none())
            {
                return false;
            }
            submit(Some(key.text.clone()));
            true
        })
    };

    let query: Rc<dyn Fn()> = {
        let submit = submit.clone();
        Rc::new(move || submit(None))
    };

    let clear: Rc<dyn Fn()> = {
        let apply_text = apply_text.clone();
        let on_text_change = on_text_change.clone();
        Rc::new(move || {
            apply_text(SharedString::from(""));
            on_text_change(SharedString::from(""));
            close();
            after_answer(move || anchor.focus());
        })
    };

    let move_active = {
        let apply_text = apply_text.clone();
        let on_suggestion_chosen = on_suggestion_chosen.clone();
        Rc::new(move |forward: bool| {
            let current = active.get_untracked();
            let next = rows.with_untracked(|rows| {
                let current = current.as_ref().and_then(|key| enabled_index(rows, key));
                next_enabled(rows, current, forward).map(|index| rows[index].key.clone())
            });
            if let Some(key) = next {
                active.set(Some(key.clone()));
                apply_text(key.text.clone());
                on_suggestion_chosen(key.text.clone());
                if let Some(row) = row_refs.with(|refs| refs.get(&key).copied()) {
                    row.reveal(
                        RevealOptions::default()
                            .vertical(ScrollAlignment::Nearest)
                            .horizontal(ScrollAlignment::Nearest)
                            .animated(false),
                    );
                }
            }
        })
    };

    // The native editor consumes arrow keys for caret movement and does not
    // forward them as key presses; the window binding still sees them.
    let key_action: Rc<dyn Fn(&str)> = {
        let query = query.clone();
        let move_active = move_active.clone();
        let choose_key = choose.clone();
        Rc::new(move |key: &str| {
            if disabled.get_untracked() {
                return;
            }
            match key {
                "ArrowDown" | "ArrowUp" if focused.get_untracked() => {
                    if !open.get_untracked() {
                        open.set(!rows.with_untracked(Vec::is_empty));
                    }
                    move_active(key == "ArrowDown");
                }
                "Enter" => {
                    if !active
                        .get_untracked()
                        .as_ref()
                        .is_some_and(|key| choose_key(key))
                    {
                        query();
                    }
                }
                "Escape" => close(),
                _ => {}
            }
        })
    };

    {
        let key_action = key_action.clone();
        effect(move || {
            if !focused.get() || disabled.get() {
                return;
            }
            for (name, direction) in [("down", true), ("up", false)] {
                let key_action = key_action.clone();
                on_key_with(
                    name,
                    KeyOptions {
                        when: When::Always,
                        repeat: true,
                        ..KeyOptions::default()
                    },
                    move |_| key_action(if direction { "ArrowDown" } else { "ArrowUp" }),
                );
            }
        });
    }

    let accessible_label = if header.is_empty() {
        placeholder
    } else {
        header
    };
    let clear_icon = fluent_glyph("dismiss");
    let has_query = query_icon.is_some();
    let query_column = if has_query {
        QUERY_LEFT_MARGIN + BUTTON_COLUMN
    } else {
        0.0
    };
    let right_inset = BUTTON_COLUMN + query_column + RIGHT_MARGIN;

    let input = {
        let on_text_change = on_text_change.clone();
        input()
            .element_ref(&anchor)
            .label(accessible_label)
            .value(move || text.get())
            .placeholder(placeholder)
            .disabled(move || disabled.get())
            .focusable(move || !disabled.get())
            .on_change(move |value: &str| {
                if disabled.get_untracked() {
                    return;
                }
                if expected.get().as_deref() == Some(value) {
                    expected.replace(None);
                    return;
                }
                text.set(value.to_owned());
                active.set(None);
                pressed_row.set(None);
                on_text_change(SharedString::from(value.to_owned()));
                open.set(
                    focused.get_untracked()
                        && !disabled.get_untracked()
                        && !rows.with_untracked(Vec::is_empty),
                );
            })
            .on_key_press(move |key: &str| {
                if disabled.get_untracked() {
                    return;
                }
                if key.chars().count() == 1 || key == "Backspace" {
                    expected.replace(None);
                }
                if matches!(key, "Enter" | "Escape") {
                    key_action(key);
                }
            })
            .on_focus(move || focused.set(true))
            .on_blur(move || {
                focused.set(false);
                if open.get_untracked() {
                    // Windows moves focus to the host before dispatching a
                    // pointer down on a suggestion. Let that press start.
                    nsh_core::element::request_animation_frame(move |_| {
                        if !focused.get_untracked() && pressed_row.get_untracked().is_none() {
                            close();
                        }
                    });
                }
            })
            .h_full()
            .w_full()
            .pl(px(10.0))
            .pr(px(right_inset))
            .border(px(0.0))
            .bg(AdaptiveColor::TRANSPARENT)
            .text_size(px(14.0))
            .text_color(move || {
                if disabled.get() {
                    p.disabled_text
                } else {
                    p.ink
                }
            })
            .placeholder_color(move || color(p.muted))
            .caret_color(move || color(p.ink))
            .selection_color(move || color(p.focus))
    };

    // Draw the rounded fill and border on a non-interactive underlay so
    // thickening the focused bottom border from 1 to 2 DIP matches WinUI's
    // sibling BorderElement and does not shrink or shift the inner input.
    let chrome = view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .rounded(px(FIELD_RADIUS))
        .style_when(
            move || open.get(),
            |style| style.rounded_bl(px(0.0)).rounded_br(px(0.0)),
        )
        .border(px(FIELD_BORDER))
        .border_color(move || {
            if p.high_contrast {
                p.ink
            } else {
                Palette::CONTROL_EDGE
            }
        })
        .border_b(move || {
            px(if focused.get() && !disabled.get() {
                2.0
            } else {
                1.0
            })
        })
        .border_b_color(move || {
            if disabled.get() {
                Palette::CONTROL_EDGE
            } else if focused.get() {
                p.focus
            } else if p.high_contrast {
                p.ink
            } else {
                Palette::CONTROL_EDGE_STRONG
            }
        })
        .bg(move || {
            if disabled.get() {
                p.control_fill_disabled
            } else if focused.get() {
                p.surface
            } else {
                p.control_fill
            }
        });

    let field = view()
        .element_ref(&field_anchor)
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .w_full()
        .min_w(px(MIN_WIDTH))
        .h(px(FIELD_HEIGHT))
        .p(px(FIELD_BORDER))
        .on_layout(move |bounds: &Bounds<Points>| {
            if bounds.size.width.0 != field_width.get_untracked() {
                field_width.set(bounds.size.width.0);
            }
        })
        .child(chrome)
        .child(input);

    let field = if has_query {
        field.child(button(
            p,
            query_icon.clone(),
            SharedString::from("Submit query"),
            disabled,
            query.clone(),
            RIGHT_MARGIN,
            HelperButton::Query,
        ))
    } else {
        field
    };

    let field = field.child(when(
        move || !text.get().is_empty(),
        move || {
            button(
                p,
                clear_icon.clone(),
                SharedString::from("Clear text"),
                disabled,
                clear.clone(),
                RIGHT_MARGIN + query_column,
                HelperButton::Clear,
            )
        },
    ));

    let flyout = move || {
        view()
            .w(px(field_width.get().max(MIN_WIDTH)))
            .flex_col()
            .style_with(move |style| {
                style
                    .rounded(px(FLYOUT_RADIUS))
                    .rounded_tl(px(0.0))
                    .rounded_tr(px(0.0))
            })
            .border(px(1.0))
            .border_color(move || p.flyout_edge())
            .bg(p.surface)
            .py(px(2.0))
            .style_with(move |style| p.theme_shadow(style, 32.0))
            .child(scroll().max_h(px(MAX_LIST_HEIGHT)).child(
                view().flex_col().role(AccessibilityRole::List).child({
                    let choose = choose.clone();
                    each(
                        rows,
                        |row: &SuggestionRow| row.key.clone(),
                        move |row, _| {
                            let choose = choose.clone();
                            let key = row.with_untracked(|row| row.key.clone());
                            let row_ref = element_ref();
                            row_refs.with(|refs| refs.insert(key.clone(), row_ref));
                            {
                                let key = key.clone();
                                cleanup(move || {
                                    row_refs.with(|refs| {
                                        if refs.get(&key) == Some(&row_ref) {
                                            refs.remove(&key);
                                        }
                                    });
                                });
                            }
                            let row_disabled =
                                move || disabled.get() || row.with(|row| row.item.disabled);
                            let selected = {
                                let key = key.clone();
                                move || {
                                    !row_disabled()
                                        && active.with(|active| active.as_ref() == Some(&key))
                                }
                            };
                            view()
                                .element_ref(&row_ref)
                                .relative()
                                .flex()
                                .flex_row()
                                .items_center()
                                .w_full()
                                .min_h(move || {
                                    px(if row.with(|row| row.item.description.is_some()) {
                                        44.0
                                    } else {
                                        32.0
                                    })
                                })
                                .pl(px(12.0))
                                .pr(px(12.0))
                                .rounded(px(3.0))
                                .role(AccessibilityRole::Menuitem)
                                .focusable(false)
                                .disabled(row_disabled)
                                .accessibility_state({
                                    let selected = selected.clone();
                                    move || AccessibilityState {
                                        selected: selected(),
                                        disabled: row_disabled(),
                                        ..AccessibilityState::default()
                                    }
                                })
                                .style_when(selected.clone(), |style| style.bg(p.subtle_fill_hover))
                                .hover(move |style| style.bg(p.subtle_fill_hover))
                                .disabled_style(|style| style.bg(AdaptiveColor::TRANSPARENT))
                                .on_press({
                                    let key = key.clone();
                                    move || {
                                        choose(&key);
                                    }
                                })
                                .on_press_down({
                                    let key = key.clone();
                                    move |_: &PressEvent| {
                                        if !disabled.get_untracked()
                                            && !row.with_untracked(|row| row.item.disabled)
                                        {
                                            pressed_row.set(Some(key.clone()));
                                        }
                                    }
                                })
                                .on_press_up(move |_: &PressEvent| {
                                    pressed_row.set(None);
                                    if !focused.get_untracked() {
                                        // NSH calls on_press immediately after on_press_up
                                        // for a completed press. Close here only if it cancels.
                                        after_answer(move || {
                                            if !focused.get_untracked()
                                                && pressed_row.get_untracked().is_none()
                                            {
                                                close();
                                            }
                                        });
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
                                        .bg(p.action)
                                        .origin_center()
                                        .scale_y(move || {
                                            if !selected() {
                                                0.0_f32
                                            } else if pressed_row
                                                .with(|pressed| pressed.as_ref() == Some(&key))
                                            {
                                                pill::PRESSED_SCALE
                                            } else {
                                                1.0_f32
                                            }
                                        })
                                        .transition_transform()
                                        .duration(pill_anim_ms)
                                        .ease_bezier(0.0, 0.0, 0.0, 1.0)
                                        .accessibility_elements_hidden(true),
                                )
                                .child(dynamic(move || {
                                    row.with(|row| row.item.icon.clone()).map(|icon| {
                                        svg(icon)
                                            .size(px(20.0))
                                            .mr(px(8.0))
                                            .flex_none()
                                            .text_color(move || {
                                                if row_disabled() {
                                                    p.disabled_text
                                                } else {
                                                    p.muted
                                                }
                                            })
                                            .accessibility_elements_hidden(true)
                                    })
                                }))
                                .child(
                                    view()
                                        .flex_col()
                                        .flex_1()
                                        .min_w(px(0.0))
                                        .justify_center()
                                        .child(
                                            text_label(
                                                row.with_untracked(|row| row.key.text.clone()),
                                            )
                                            .truncate()
                                            .text_size(px(14.0))
                                            .text_color(move || {
                                                if row_disabled() {
                                                    p.disabled_text
                                                } else {
                                                    p.ink
                                                }
                                            }),
                                        )
                                        .child(when(
                                            move || row.with(|row| row.item.description.is_some()),
                                            move || {
                                                text_label(move || {
                                                    row.with(|row| {
                                                        row.item
                                                            .description
                                                            .clone()
                                                            .unwrap_or_default()
                                                    })
                                                })
                                                .truncate()
                                                .text_size(px(12.0))
                                                .text_color(p.muted)
                                            },
                                        )),
                                )
                        },
                    )
                }),
            ))
    };

    view()
        .flex_col()
        .gap(px(8.0))
        .w_full()
        .children((!header.is_empty()).then(|| {
            text_label(header)
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(move || {
                    if disabled.get() {
                        p.disabled_text
                    } else {
                        p.ink
                    }
                })
        }))
        .child(field)
        .child(when(
            move || open.get(),
            move || {
                overlay()
                    .anchor(&field_anchor)
                    .placement(Placement::Bottom)
                    .align(Align::Start)
                    .offset(px(0.0))
                    .margin(px(8.0))
                    .on_press_outside(move |_: &Point<Points>| close())
                    .on_cancel(close)
                    .child(flyout())
                    .into_element()
            },
        ))
}

enum HelperButton {
    Clear,
    Query,
}

fn button(
    p: Palette,
    icon: Option<ImageSrc>,
    label: SharedString,
    disabled: Prop<bool>,
    on_press: Rc<dyn Fn()>,
    right: f32,
    kind: HelperButton,
) -> impl IntoElement {
    let (height, inset_x, inset_y) = match kind {
        HelperButton::Clear => (FIELD_HEIGHT, 0.0, 4.0), // AutoSuggestBoxDeleteButtonMargin
        HelperButton::Query => (28.0, 1.0, 3.0),         // AutoSuggestBoxInnerButtonMargin
    };
    view()
        .absolute()
        .right(px(right))
        .top(px((FIELD_HEIGHT - height) / 2.0))
        .w(px(BUTTON_COLUMN))
        .h(px(height))
        .flex()
        .items_center()
        .justify_center()
        .group_named(HELPER_BUTTON_GROUP)
        .focusable(false)
        .role(AccessibilityRole::Button)
        .label(label)
        .disabled(disabled)
        .disabled_style(|style| style.opacity(0.4))
        .child(
            view()
                .absolute()
                .left(px(inset_x))
                .right(px(inset_x))
                .top(px(inset_y))
                .bottom(px(inset_y))
                .rounded(px(FIELD_RADIUS))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .group_hover_named(HELPER_BUTTON_GROUP, move |style| {
                    style.bg(move || {
                        if disabled.get() {
                            AdaptiveColor::TRANSPARENT
                        } else {
                            p.subtle_fill_hover
                        }
                    })
                })
                .group_active_named(HELPER_BUTTON_GROUP, move |style| {
                    style.bg(move || {
                        if disabled.get() {
                            AdaptiveColor::TRANSPARENT
                        } else {
                            p.subtle_fill_pressed
                        }
                    })
                }),
        )
        .on_press(move || {
            if !disabled.get_untracked() {
                on_press();
            }
        })
        .child(match icon {
            Some(icon) => svg(icon)
                .size(px(GLYPH_SIZE))
                .text_color(move || {
                    if disabled.get() {
                        p.disabled_text
                    } else {
                        p.muted
                    }
                })
                .into_element(),
            None => text_label("×")
                .text_size(px(14.0))
                .text_color(p.muted)
                .into_element(),
        })
}

fn fluent_glyph(name: &str) -> Option<ImageSrc> {
    icon_variant(name, GLYPH_SIZE as u16, IconStyle::Regular, None)
        .and_then(|variant| variant.svg_markup().ok())
        .map(|markup| ImageSrc::svg_markup(&markup))
}

/// The next choosable row in list order, wrapping at either end.
fn next_enabled(items: &[SuggestionRow], current: Option<usize>, forward: bool) -> Option<usize> {
    let len = items.len();
    if len == 0 {
        return None;
    }
    let mut index = match current {
        Some(index) if index < len => {
            if forward {
                (index + 1) % len
            } else {
                (index + len - 1) % len
            }
        }
        _ => {
            if forward {
                0
            } else {
                len - 1
            }
        }
    };
    for _ in 0..len {
        if !items[index].item.disabled {
            return Some(index);
        }
        index = if forward {
            (index + 1) % len
        } else {
            (index + len - 1) % len
        };
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<SuggestionRow> {
        suggestion_rows(&[
            AutoSuggestItem::new("Alpha"),
            AutoSuggestItem::new("No results found").disabled(true),
            AutoSuggestItem::new("Beta"),
        ])
    }

    #[test]
    fn navigation_skips_disabled_rows_and_wraps() {
        assert_eq!(next_enabled(&items(), None, true), Some(0));
        assert_eq!(next_enabled(&items(), Some(0), true), Some(2));
        assert_eq!(next_enabled(&items(), Some(2), true), Some(0));
        assert_eq!(next_enabled(&items(), None, false), Some(2));
        assert_eq!(next_enabled(&items(), Some(2), false), Some(0));
    }

    #[test]
    fn navigation_stops_when_every_row_is_disabled() {
        let all = suggestion_rows(&[AutoSuggestItem::new("Only").disabled(true)]);
        assert_eq!(next_enabled(&all, None, true), None);
        assert_eq!(next_enabled(&[], None, true), None);
    }
}
