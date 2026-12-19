//! Fluent styling over the published NSH base controls.

use std::rc::Rc;

use nsh_base::{ContextMenuEvents, context_menu, menu_item};
use nsh_core::{
    element::{
        ElementRef, ImageSrc, KeyOptions, StyleRefinement, after_render, on_key_with, overlay, svg,
    },
    keymap::When,
    prelude::*,
};

mod auto_suggest_box;
mod button;
mod checkbox;
mod combo_box;
mod drop_down_chevron;
mod hyperlink;
mod interaction;
mod radio;
mod selection_pill;
mod slider;
mod split_button;
mod switch;
mod toggle_input;
mod toggle_switch;

pub use self::auto_suggest_box::{
    AutoSuggestBoxOptions, AutoSuggestItem, AutoSuggestSubmission, fluent_auto_suggest_box,
};
use self::button::{BUTTON_FILL_GROUP, BUTTON_RADIUS, button_padding, button_shell, button_text};
pub use self::button::{
    ButtonAppearance, REPEAT_DELAY_MS, REPEAT_INTERVAL_MS, fluent_button, fluent_button_with,
    fluent_icon_button, fluent_repeat_button, fluent_repeat_button_with, fluent_toggle_button,
    fluent_toggle_button_with, fluent_toggle_icon_button,
};
pub use self::checkbox::{CheckboxState, fluent_checkbox};
pub use self::combo_box::fluent_combo_box;
use self::drop_down_chevron::ChevronMotion;
pub use self::hyperlink::{fluent_hyperlink, fluent_hyperlink_with};
use self::interaction::focus;
pub use self::radio::{
    RadioOption, fluent_radio, fluent_radio_buttons, fluent_radio_buttons_row, fluent_radio_group,
};
pub use self::slider::{
    SliderOrientation, SliderSettings, SliderSnapTo, SliderTickPlacement, fluent_slider,
    fluent_slider_with_commit,
};
pub use self::split_button::{
    fluent_split_button, fluent_toggle_split_button, fluent_toggle_split_button_with,
};
pub use self::switch::fluent_switch;
pub use self::toggle_switch::{fluent_toggle_switch, fluent_toggle_switch_with_content};
use crate::{
    material::{ACRYLIC_FALLBACK, acrylic_style, acrylic_texture, transparency_enabled},
    theme::FluentTheme,
};

const CLEAR: AdaptiveColor = AdaptiveColor::TRANSPARENT;

const MENU_RADIUS: f32 = 8.0;
const MENU_SHADOW_DEPTH: f32 = 32.0;
const MENU_SHADOW_BLEED: f32 = 32.0;
const MENU_GAP: f32 = 4.0;
// WinUI's FlyoutThemeMinWidth is 96 DIP, inside the presenter border.
const MENU_MIN_CONTENT_WIDTH: f32 = 96.0;
// WinUI MenuPopupThemeTransition: 250 ms reveal, 83 ms linear fade out.
const MENU_OPEN_MS: f32 = 250.0;
const MENU_CLOSE_MS: f32 = 83.0;
const MENU_CLOSED_RATIO: f32 = 0.5;
const CHEVRON_SIZE: f32 = 12.0;
const CHEVRON_GAP: f32 = 8.0;
const CHEVRON_DOWN_ICON: &str = include_str!("../assets/drop-down-chevron.svg");

/// What a drop-down button shows: its own words, or an icon the caller names.
///
/// AnyElement is far larger than a Prop, but it has to stay direct: the
/// variants are consumed as children, and a box would have to be unwrapped at
/// every call site.
#[allow(clippy::large_enum_variant)]
enum DropDownContent {
    Label(Prop<SharedString>),
    Icon(AnyElement),
}

/// A text row in a menu flyout, WinUI's `MenuFlyoutItem`.
pub fn fluent_menu_item(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    select: impl Fn() + 'static,
) -> nsh_base::MenuItemElement {
    let label = label.into();
    menu_item_shell(label, disabled.into(), select)
        .child(text(label).accessibility_elements_hidden(true))
}

/// A menu row with a decorative leading icon. Size the icon for the 16 DIP slot.
/// The label alone supplies the row's accessible name.
pub fn fluent_menu_item_with_icon(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    select: impl Fn() + 'static,
    icon: impl IntoElement,
) -> nsh_base::MenuItemElement {
    let label = label.into();
    menu_item_shell(label, disabled.into(), select)
        // WinUI reserves 28 DIP before the text, including the 16 DIP icon.
        .gap(px(12.0))
        .child(
            view()
                .size(px(16.0))
                .flex_none()
                .items_center()
                .justify_center()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(icon),
        )
        .child(text(label).accessibility_elements_hidden(true))
}

fn menu_item_shell(
    label: Prop<SharedString>,
    disabled: Prop<bool>,
    select: impl Fn() + 'static,
) -> nsh_base::MenuItemElement {
    let palette = FluentTheme::current().palette;
    menu_item()
        .accessibility_label(Prop::bind(move || Some(label.get())))
        .disabled(disabled)
        .flex_row()
        .items_center()
        .mx(px(4.0))
        .my(px(2.0))
        // MenuFlyoutItemThemePaddingNarrow for desktop input.
        .px(px(11.0))
        .pt(px(4.0))
        .pb(px(5.0))
        .rounded(px(BUTTON_RADIUS))
        .text_size(px(14.0))
        // The 18 DIP line box matches the measured WinUI desktop row on NSH.
        .line_height(px(18.0))
        .text_color(move || {
            if disabled.get() {
                palette.disabled_text
            } else {
                palette.ink
            }
        })
        .hover(move |style| style.bg(palette.subtle_fill_hover))
        .active(move |style| style.bg(palette.subtle_fill_pressed))
        .focus_visible(move |style| focus(style, palette))
        .on_select(select)
}

/// The sliding menu surface, clipped by NSH's popup.
fn menu_surface(
    theme: FluentTheme,
    offset: &impl Animated,
    visible: impl Fn() -> bool + 'static,
    acrylic: Signal<bool>,
    items: impl IntoElement,
) -> nsh_core::element::View {
    let palette = theme.palette;
    let border = if palette.high_contrast { 2.0 } else { 1.0 };
    view()
        .relative()
        .flex_col()
        .min_w(px(MENU_MIN_CONTENT_WIDTH + 2.0 * border))
        .rounded(px(MENU_RADIUS))
        .border(px(border))
        .border_color(palette.flyout_edge())
        // WinUI supplies a separate system backdrop underneath the stroke.
        // In the in-window popup, cover the border box with our material so
        // the translucent stroke composites over blur instead of page text.
        .child(
            view()
                .absolute()
                .left(px(-border))
                .right(px(-border))
                .top(px(-border))
                .bottom(px(-border))
                .rounded(px(MENU_RADIUS))
                .bg(move || {
                    if palette.high_contrast {
                        palette.surface
                    } else if acrylic.get() {
                        CLEAR
                    } else {
                        ACRYLIC_FALLBACK
                    }
                })
                .style_when(move || acrylic.get(), acrylic_style)
                .overflow_hidden()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(when(
                    move || acrylic.get(),
                    || {
                        image(acrylic_texture())
                            .size_full()
                            .object_fit(ResizeMode::Stretch)
                            .pointer_events(PointerEvents::None)
                            .accessibility_elements_hidden(true)
                    },
                )),
        )
        // MenuFlyoutPresenterThemePadding: 0,2,0,2.
        .py(px(2.0))
        // The overlay stays anchored and clips this translated child. Move
        // its contents and border together, without scaling text.
        .bind_translate_y(offset)
        .opacity(move || f32::from(visible() || theme.reduced_motion()))
        .child(items)
}

fn menu_exit(style: StyleRefinement) -> StyleRefinement {
    style
        .opacity(0.0)
        .transition_opacity()
        .duration(MENU_CLOSE_MS)
        .ease_linear()
}

fn menu_shadow(
    theme: FluentTheme,
    placement: Signal<Option<(Placement, Bounds<Points>)>>,
    offset: &impl Animated,
    open: impl Fn() -> bool + 'static,
) -> nsh_core::element::View {
    let pad = MENU_SHADOW_BLEED;
    // Clip the moving shadow on the trigger side. The other three sides
    // leave room for the blur outside the popup's clip.
    view()
        .absolute()
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
        .style_with(move |style| {
            let Some((side, bounds)) = placement.get() else {
                return style.size_0();
            };
            let top = if side == Placement::Top {
                pad
            } else {
                MENU_GAP
            };
            style
                .left(px(bounds.origin.x.0 - pad))
                .top(px(bounds.origin.y.0 - top))
                .w(px(bounds.size.width.0 + 2.0 * pad))
                .h(px(bounds.size.height.0 + pad + MENU_GAP))
        })
        .style_with(move |style| {
            if open() {
                style
            } else if theme.reduced_motion() {
                style.opacity(0.0)
            } else {
                menu_exit(style)
            }
        })
        .child(
            view()
                .absolute()
                .left(px(pad))
                .style_with(move |style| {
                    let Some((side, bounds)) = placement.get() else {
                        return style.size_0();
                    };
                    let top = if side == Placement::Top {
                        pad
                    } else {
                        MENU_GAP
                    };
                    style
                        .top(px(top))
                        .w(bounds.size.width)
                        .h(bounds.size.height)
                })
                .style_when(true, move |style| {
                    theme
                        .palette
                        .theme_shadow(style.rounded(px(MENU_RADIUS)), MENU_SHADOW_DEPTH)
                })
                .pointer_events(PointerEvents::None)
                .bind_translate_y(offset),
        )
}

fn drop_down_trigger(
    theme: FluentTheme,
    content: DropDownContent,
    name: Prop<Option<SharedString>>,
    disabled: Prop<bool>,
    pressed: Signal<bool>,
    motion: ChevronMotion,
) -> nsh_base::ButtonElement {
    let palette = theme.palette;
    let (chevron_ink, chevron_hot) = if palette.high_contrast {
        (palette.accent_fill_hover, palette.action)
    } else {
        (palette.muted, palette.ink_tertiary)
    };
    let disabled_chevron = format!(
        "group-disabled/{BUTTON_FILL_GROUP}:text-[{}]! dark:group-disabled/{BUTTON_FILL_GROUP}:text-[{}]!",
        palette.disabled_text.light.to_hex(),
        palette.disabled_text.dark.to_hex(),
    );
    let chevron = view()
        .ml(px(CHEVRON_GAP))
        .flex_none()
        .pointer_events(PointerEvents::None)
        .text_color(chevron_ink)
        .group_hover_named(BUTTON_FILL_GROUP, move |style| {
            style.text_color(chevron_hot)
        })
        .group_active_named(BUTTON_FILL_GROUP, move |style| {
            style.text_color(chevron_hot)
        })
        .app_class(Some(disabled_chevron.into()))
        .accessibility_elements_hidden(true)
        .child(
            view()
                .size(px(CHEVRON_SIZE))
                .bind_translate_y(&motion.offset)
                .child(svg(ImageSrc::svg_markup(CHEVRON_DOWN_ICON)).size_full()),
        );

    let trigger = button_shell(theme, ButtonAppearance::Default, disabled, name)
        .flex_row()
        .h(px(32.0))
        .on_press_down(move || pressed.set(true))
        .on_press_up(move || pressed.set(false));
    let trigger = match content {
        DropDownContent::Label(label) => button_padding(trigger).child(button_text(label)),
        DropDownContent::Icon(icon) => trigger.px(px(11.0)).child(
            view()
                .size(px(20.0))
                .flex_none()
                .items_center()
                .justify_center()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(icon),
        ),
    };
    trigger.child(chevron)
}

#[derive(Clone, PartialEq, Props)]
struct FlyoutButtonSlotProps {
    button: Prop<Option<Slot>>,
    open: Prop<bool>,
    disabled: Prop<bool>,
}

#[derive(Clone, Event)]
enum FlyoutButtonSlotEvent {
    Open,
    KeyboardPress,
}

#[component]
fn FlyoutButtonSlot(
    props: FlyoutButtonSlotProps,
    cx: Scope<FlyoutButtonSlotEvent>,
) -> impl IntoElement {
    let focused = signal(false);
    effect(move || {
        if focused.get() && !props.open.get() && !props.disabled.get() {
            for key in ["down", "up"] {
                on_key_with(
                    key,
                    KeyOptions {
                        when: When::NotEditing,
                        repeat: false,
                        for_focus: true,
                        ..Default::default()
                    },
                    move |_| cx.emit(FlyoutButtonSlotEvent::Open),
                );
            }
        }
    });
    props.button.place(move |button| {
        button
            .accessibility_state(move || AccessibilityState {
                expanded: Some(props.open.get()),
                has_popup: true,
                ..AccessibilityState::default()
            })
            .on_focus(move || focused.set(true))
            .on_blur(move || focused.set(false))
            .when(cfg!(windows), |button| {
                // Windows NSH activates a focused Button on key down without
                // PressDown/PressUp. Observe the key without consuming it.
                button.on_key_down(move |key: &nsh_core::KeyEvent| {
                    if !key.repeat
                        && !key.default_prevented
                        && !key.modifiers.ctrl
                        && !key.modifiers.alt
                        && !key.modifiers.cmd
                        && matches!(key.key.as_str(), "Enter" | " ")
                        && !props.disabled.get_untracked()
                    {
                        cx.emit(FlyoutButtonSlotEvent::KeyboardPress);
                    }
                })
            })
            // Keep secondary clicks on the Button and the popup anchored below it.
            .on_context_menu(|_: &ContextMenuEvent| {})
    })
}

fn drop_down(
    content: DropDownContent,
    name: Prop<Option<SharedString>>,
    disabled: Prop<bool>,
    open: Prop<Option<bool>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    items: impl IntoElement,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let local_open = signal(default_open);
    let is_open = computed(move || open.get().unwrap_or_else(|| local_open.get()));
    let request = stored(Rc::new(on_open_change));
    let change = move |next| {
        if next == is_open.get_untracked() || (next && disabled.get_untracked()) {
            return;
        }
        request.get()(next);
        if open.get_untracked().is_none() {
            local_open.set(next);
        }
    };
    let pressed = signal(false);
    let chevron = ChevronMotion::new(theme, disabled, pressed);
    let focus_ref = element_ref();
    let trigger = drop_down_trigger(theme, content, name, disabled, pressed, chevron)
        .element_ref(&focus_ref)
        .on_press(move || change(!is_open.get_untracked()));
    let trigger = flyout_button_slot()
        .open(is_open)
        .disabled(disabled)
        .on_open(move || change(true))
        .on_keyboard_press(move || {
            if !pressed.get_untracked() {
                chevron.tap();
            }
        })
        .button(trigger);
    anchored_menu(
        theme,
        move || is_open.get(),
        change,
        focus_ref,
        trigger,
        items,
    )
}

/// The app-driven menu popup shared by DropDownButton and SplitButton: the
/// entrance motion, the dismiss shield, the shadow and the focus handoff,
/// around whatever `trigger` the caller places.
///
/// `change` receives every open or close request the popup itself makes — a
/// menu selection or an outside press — so the caller owns the state.
fn anchored_menu(
    theme: FluentTheme,
    is_open: impl Fn() -> bool + Copy + 'static,
    change: impl Fn(bool) + Copy + 'static,
    focus: ElementRef,
    trigger: impl IntoElement,
    items: impl IntoElement,
) -> impl IntoElement {
    let surface_ref = element_ref();
    let was_open = stored(false);
    effect(move || {
        let open = is_open();
        if was_open.replace(open) && !open {
            after_render(move || focus.focus_back(surface_ref));
        }
    });
    let offset = animated_value(0.0);
    let placement = signal(None);
    let positioned = move || placement.get().is_some();
    let acrylic = signal(!theme.palette.high_contrast && transparency_enabled());
    let generation = stored(0_u64);
    effect(move || {
        if theme.reduced_motion() {
            // Cancel an in-flight entrance if the system preference changes.
            generation.replace(generation.get().wrapping_add(1));
            offset.set(0.0);
        }
    });
    // The native ContextMenu focuses its first enabled item on an app-driven
    // opening. The Button supplies activation and the expanded state.
    let mut menu = context_menu()
        .disabled(true)
        .popup_style(|style| style.rounded(px(MENU_RADIUS)));
    if !theme.app_reduced_motion() {
        menu = menu.popup_ending_style(menu_exit);
    }
    let menu = menu
        .on_position(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::Position(side, bounds, _) = event {
                let first_position = placement.get_untracked().is_none();
                if first_position {
                    acrylic.set(!theme.palette.high_contrast && transparency_enabled());
                }
                if first_position && !theme.reduced_motion() {
                    // Measure the actual placed viewport, including a possible
                    // flip above the trigger. The first visible frame is offset.
                    let direction = if *side == Placement::Top { 1.0 } else { -1.0 };
                    offset.set(direction * bounds.size.height.0 * MENU_CLOSED_RATIO);
                    let id = generation.get();
                    request_animation_frame(move |_| {
                        if generation.get() == id {
                            offset.timing(0.0, MENU_OPEN_MS, Easing::Bezier(0.0, 0.0, 0.0, 1.0));
                        }
                    });
                }
                placement.set(Some((*side, *bounds)));
            }
        })
        .on_close(move || {
            generation.replace(generation.get().wrapping_add(1));
            offset.set(0.0);
            placement.set(None);
        })
        .open(move || Some(is_open()))
        .offset(px(MENU_GAP))
        // A geometry-only sibling, not an ancestor of the real trigger.
        // NSH's ContextMenu can cancel descendant touch presses on hold even
        // with disabled(true). This anchor cannot receive those touches.
        .trigger(
            view()
                .size_full()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .on_open_change(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::OpenChange(false, _) = event {
                change(false);
            }
        })
        .child(menu_surface(theme, &offset, positioned, acrylic, items).element_ref(&surface_ref));

    // Mount the transparent hit target below the menu so NSH's native
    // outside-press listener can dismiss it without activating the page.
    view()
        .child(when(
            move || is_open() || positioned(),
            move || {
                overlay()
                    .pointer_events(move || {
                        if is_open() {
                            PointerEvents::Auto
                        } else {
                            PointerEvents::None
                        }
                    })
                    .inset_0()
                    .focusable(false)
                    .accessibility_elements_hidden(true)
                    .on_context_menu(|_: &ContextMenuEvent| {})
                    .on_press(|| {})
                    .when(!theme.palette.high_contrast, move |shield| {
                        shield.child(menu_shadow(theme, placement, &offset, is_open))
                    })
            },
        ))
        .relative()
        .child(
            view()
                .absolute()
                .inset_0()
                .pointer_events(PointerEvents::BoxNone)
                .child(menu.size_full().pointer_events(PointerEvents::BoxNone)),
        )
        .child(trigger)
}

/// A button that opens a menu flyout, WinUI's `DropDownButton` with a label.
///
/// `label` is both the visible text and the accessible name. `open` is the
/// controlled value: `None` lets the button keep its own state, while `Some`
/// sends every request — a click, a key, a menu item, assistive technology —
/// to `on_open_change` before anything becomes visible. `items` is the menu
/// content, usually a column of [`fluent_menu_item`] rows.
pub fn fluent_drop_down_button(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    items: impl IntoElement,
) -> impl IntoElement {
    let label = label.into();
    let name = Prop::bind(move || Some(label.get()));
    drop_down(
        DropDownContent::Label(label),
        name,
        disabled.into(),
        open.into(),
        default_open,
        on_open_change,
        items,
    )
}

/// A button that opens a menu flyout and shows only an icon.
///
/// `accessibility_label` names the button. The icon factory supplies the
/// decorative content, which is hidden from assistive technology along with
/// the chevron.
pub fn fluent_drop_down_icon_button(
    accessibility_label: impl Into<Prop<SharedString>>,
    icon: impl Fn() -> AnyElement + 'static,
    disabled: impl Into<Prop<bool>>,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    items: impl IntoElement,
) -> impl IntoElement {
    let label = accessibility_label.into();
    let name = Prop::bind(move || Some(label.get()));
    drop_down(
        DropDownContent::Icon(icon()),
        name,
        disabled.into(),
        open.into(),
        default_open,
        on_open_change,
        items,
    )
}
