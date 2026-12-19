//! Text and icon triggers for the shared menu flyout.

use std::rc::Rc;

use nsh_core::{
    element::{ImageSrc, KeyOptions, on_key_with, svg},
    keymap::When,
    prelude::*,
};

use super::button::{
    BUTTON_FILL_GROUP, ButtonAppearance, button_padding, button_shell, button_text,
};
use super::drop_down_chevron::{CHEVRON_DOWN_ICON, ChevronMotion};
use super::menu::anchored_menu;
use crate::theme::FluentTheme;

const CHEVRON_SIZE: f32 = 12.0;
const CHEVRON_GAP: f32 = 8.0;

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

/// A button that opens a menu flyout, WinUI's `DropDownButton` with a label.
///
/// `label` is both the visible text and the accessible name. `open` is the
/// controlled value: `None` lets the button keep its own state, while `Some`
/// sends every request — a click, a key, a menu item, assistive technology —
/// to `on_open_change` before anything becomes visible. `items` is the menu
/// content, usually a column of [`fluent_menu_item`](super::fluent_menu_item) rows.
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
