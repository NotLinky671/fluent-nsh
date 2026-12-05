//! WinUI's `SplitButton`: two independently invokable halves in one control.
//!
//! The primary half carries the content and its activation; the secondary half
//! opens the flyout. Both halves are plain pressable views inside one focusable
//! wrapper: the wrapper owns the tab stop, the keyboard contract and the
//! accessible name, and the halves stay out of the tab order and the UIA tree —
//! WinUI's `SplitButtonAutomationPeer` likewise exposes no children.

use std::rc::Rc;

use nsh_core::{
    AccessibilityActionDef, KeyCapture, KeyEvent, TouchEvent, TouchPhase,
    element::{ImageSrc, View},
    keymap::Key,
    prelude::*,
};

use super::{
    BUTTON_RADIUS, ChevronMotion, FILL_TRANSITION_MS, anchored_menu, button_activation_key,
    button_activation_keys, focus,
};
use crate::theme::{FluentTheme, Palette};

/// WinUI's `SplitButtonPrimaryButtonSize`.
const PRIMARY_MIN_WIDTH: f32 = 35.0;
/// WinUI's fixed secondary column (`SplitButtonSecondaryButtonSize`).
const SECONDARY_WIDTH: f32 = 35.0;
/// The chevron's 12 DIP box and WinUI's 12 DIP trailing inset.
const CHEVRON_SIZE: f32 = 12.0;
const CHEVRON_TRAILING: f32 = 12.0;

const PRIMARY_FILL_GROUP: &str = "fluent-split-primary-fill";
const SECONDARY_FILL_GROUP: &str = "fluent-split-secondary-fill";

/// A button split in two: the content half runs `press`, the chevron half
/// opens `items` as a menu flyout.
///
/// `label` is the visible text and the accessible name. `open` is the
/// controlled value, `None` letting the control keep its own state. Keyboard
/// activation uses a single tab stop: Enter/Space activate the primary half on
/// release, and F4 or Alt+Down opens the flyout. Assistive technology can invoke
/// the primary action or request menu expansion and collapse independently.
pub fn fluent_split_button(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    press: impl Fn() + 'static,
    items: impl IntoElement,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let palette = theme.palette;
    let label = label.into();
    let disabled = disabled.into();
    let open = open.into();
    let name = Prop::bind(move || Some(label.get()));
    let local_open = signal(default_open);
    let is_open = computed(move || open.get().unwrap_or_else(|| local_open.get()));
    let request = stored(Rc::new(on_open_change));
    let change = move |next: bool| {
        if next == is_open.get_untracked() || (next && disabled.get_untracked()) {
            return;
        }
        request.get()(next);
        if open.get_untracked().is_none() {
            local_open.set(next);
        }
    };

    // WinUI paints the border as a vertical gradient: the strong end sits at
    // the bottom in the light theme and climbs to the top in dark, and a press
    // collapses both ends to the soft stroke.
    let (soft, top_edge, bottom_edge) = if palette.high_contrast {
        let edge = palette.border;
        (edge, edge, edge)
    } else {
        (
            Palette::CONTROL_EDGE,
            AdaptiveColor {
                light: Palette::CONTROL_EDGE.light,
                dark: Palette::CONTROL_EDGE_STRONG.dark,
            },
            AdaptiveColor {
                light: Palette::CONTROL_EDGE_STRONG.light,
                dark: Palette::CONTROL_EDGE.dark,
            },
        )
    };
    let (chevron_ink, chevron_hot) = if palette.high_contrast {
        (palette.accent_fill_hover, palette.action)
    } else {
        (palette.muted, palette.ink_tertiary)
    };
    let ink = move || {
        if disabled.get() {
            palette.disabled_text
        } else {
            palette.ink
        }
    };

    let primary_down = signal(false);
    let secondary_down = signal(false);
    let pending_key = signal(None::<Key>);
    effect(move || {
        if disabled.get() {
            primary_down.set(false);
            secondary_down.set(false);
            pending_key.set(None);
        }
    });
    let both_pressed = move || is_open.get() || pending_key.get().is_some();
    let press = Rc::new(move || {
        if !disabled.get_untracked() {
            press();
        }
    });

    let primary = split_half(
        theme,
        PRIMARY_FILL_GROUP,
        disabled,
        primary_down,
        both_pressed,
        (soft, top_edge, bottom_edge),
    )
    .on_press_down(move || primary_down.set(true))
    .on_press_up(move || primary_down.set(false))
    .on_press({
        let press = Rc::clone(&press);
        move || press()
    })
    .child(
        text(label)
            .text_size(px(14.0))
            .font_weight(FontWeight::NORMAL)
            .text_color(ink)
            .accessibility_elements_hidden(true),
    );

    let chevron = {
        let forced = format!(
            "text-[{}]! dark:text-[{}]!",
            chevron_hot.light.to_hex(),
            chevron_hot.dark.to_hex(),
        );
        let forced_disabled = format!(
            "text-[{}]! dark:text-[{}]!",
            palette.disabled_text.light.to_hex(),
            palette.disabled_text.dark.to_hex(),
        );
        view()
            .size(px(CHEVRON_SIZE))
            .pointer_events(PointerEvents::None)
            .accessibility_elements_hidden(true)
            .text_color(chevron_ink)
            .group_hover_named(SECONDARY_FILL_GROUP, move |style| {
                style.text_color(chevron_hot)
            })
            .group_active_named(SECONDARY_FILL_GROUP, move |style| {
                style.text_color(chevron_hot)
            })
            .app_class(move || {
                if disabled.get() {
                    Some(forced_disabled.clone().into())
                } else if is_open.get() {
                    Some(forced.clone().into())
                } else {
                    None
                }
            })
            .child(svg(ImageSrc::svg_markup(super::CHEVRON_DOWN_ICON)).size_full())
    };
    let motion = ChevronMotion::new(theme, disabled, secondary_down);

    let secondary = split_half(
        theme,
        SECONDARY_FILL_GROUP,
        disabled,
        secondary_down,
        both_pressed,
        (soft, top_edge, bottom_edge),
    )
    // The half is a column, so the chevron is right-aligned on the cross axis.
    .items_end()
    .pr(px(CHEVRON_TRAILING))
    .on_press_down(move || secondary_down.set(true))
    .on_press_up(move || secondary_down.set(false))
    .on_press({
        move || {
            change(true);
            motion.tap();
        }
    })
    .child(view().bind_translate_y(&motion.offset).child(chevron));

    let divider = view()
        .flex_none()
        .w(px(1.5))
        .h_full()
        .bg(soft)
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true);

    let control_ref = element_ref();
    let wrapper = view()
        .relative()
        .flex_row()
        .h(px(32.0))
        .rounded(px(BUTTON_RADIUS))
        .overflow_hidden()
        .role(AccessibilityRole::Button)
        .optional_label(name)
        .accessibility_state(move || AccessibilityState {
            expanded: Some(is_open.get()),
            has_popup: true,
            ..AccessibilityState::default()
        })
        .disabled(disabled)
        .focusable(move || !disabled.get())
        .focus_visible(move |style| focus(style, palette))
        // Keep accessibility activation distinct from pointer presses: an
        // Invoke belongs to the primary half, never to the divider or menu.
        .accessibility_actions(move || {
            if disabled.get() {
                return Vec::new();
            }
            ["activate", "expand", "collapse"]
                .into_iter()
                .map(|name| AccessibilityActionDef {
                    name: name.into(),
                    label: None,
                })
                .collect()
        })
        .on_accessibility_action({
            let press = Rc::clone(&press);
            move |action: &str| {
                if !disabled.get_untracked() {
                    match action {
                        "activate" => press(),
                        "expand" => change(true),
                        "collapse" => change(false),
                        _ => {}
                    }
                }
            }
        })
        .capture_keys(KeyCapture::keys(button_activation_keys()))
        .on_key_down(move |event: &KeyEvent| {
            if event.repeat || disabled.get_untracked() {
                return;
            }
            if event.default_prevented {
                if pending_key.get_untracked().is_none()
                    && let Some(key) = button_activation_key(event)
                {
                    pending_key.set(Some(key));
                }
                return;
            }
            let modifiers = event.modifiers;
            if modifiers.ctrl || modifiers.cmd || modifiers.alt_graph || modifiers.shift {
                return;
            }
            match event.key.as_str() {
                "F4" if !modifiers.alt => change(true),
                "ArrowDown" if modifiers.alt => change(true),
                _ => {}
            }
        })
        .on_key_up(move |event: &KeyEvent| {
            if let Some(key) = button_activation_key(event)
                && pending_key.get_untracked() == Some(key)
            {
                pending_key.set(None);
                press();
            }
        })
        .on_blur(move || pending_key.set(None))
        .on_touch(move |event: &TouchEvent| {
            if event.phase == TouchPhase::Cancel {
                primary_down.set(false);
                secondary_down.set(false);
            }
        })
        .child(primary)
        .child(divider)
        .child(secondary)
        .element_ref(&control_ref);

    anchored_menu(
        theme,
        move || is_open.get(),
        change,
        control_ref,
        wrapper,
        items,
    )
}

/// One half of the control: a pointer-only press target, its fill layer and the
/// border sides facing out. The halves butt against a 1 DIP divider, so the left
/// half owns the left stroke and the right half the right one. Neither half is a
/// focus stop: the wrapper owns the single tab stop and the keyboard contract.
fn split_half(
    theme: FluentTheme,
    group: &'static str,
    disabled: Prop<bool>,
    down: Signal<bool>,
    both_pressed: impl Fn() -> bool + Copy + 'static,
    (soft, top_edge, bottom_edge): (AdaptiveColor, AdaptiveColor, AdaptiveColor),
) -> View {
    let palette = theme.palette;
    let left = group == PRIMARY_FILL_GROUP;
    let fill = view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(palette.control_fill)
        .group_hover_named(group, move |style| style.bg(palette.control_fill_hover))
        .group_active_named(group, move |style| style.bg(palette.control_fill_pressed))
        .app_class(move || {
            if disabled.get() {
                Some(
                    format!(
                        "group-disabled/{group}:bg-[{}]! dark:group-disabled/{group}:bg-[{}]!",
                        palette.control_fill_disabled.light.to_hex(),
                        palette.control_fill_disabled.dark.to_hex(),
                    )
                    .into(),
                )
            } else if down.get() || both_pressed() {
                Some(
                    format!(
                        "bg-[{}]! dark:bg-[{}]!",
                        palette.control_fill_pressed.light.to_hex(),
                        palette.control_fill_pressed.dark.to_hex(),
                    )
                    .into(),
                )
            } else {
                None
            }
        })
        .transition_colors()
        .duration(move || {
            if theme.reduced_motion() {
                0.0
            } else {
                FILL_TRANSITION_MS
            }
        })
        .ease_linear();

    let collapsed = move || disabled.get() || down.get() || both_pressed();
    let mut half = view()
        .disabled(disabled)
        .focusable(false)
        .accessibility_elements_hidden(true)
        .relative()
        .group_named(group)
        .items_center()
        .justify_center()
        .h_full()
        .min_w(px(PRIMARY_MIN_WIDTH))
        .border_t(px(1.0))
        .border_b(px(1.0))
        .border_t_color(move || if collapsed() { soft } else { top_edge })
        .border_b_color(move || if collapsed() { soft } else { bottom_edge })
        .child(fill);
    if left {
        half = half
            .border_l(px(1.0))
            .border_l_color(soft)
            .rounded_tl(px(BUTTON_RADIUS))
            .rounded_bl(px(BUTTON_RADIUS))
            .px(px(11.0));
    } else {
        half = half
            .border_r(px(1.0))
            .border_r_color(soft)
            .rounded_tr(px(BUTTON_RADIUS))
            .rounded_br(px(BUTTON_RADIUS))
            .min_w(px(SECONDARY_WIDTH));
    }
    half
}
