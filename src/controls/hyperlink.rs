//! HyperlinkButton content, visual states and release-based activation.

use std::rc::Rc;

use nsh_core::{KeyCapture, KeyEvent, keymap::Key, prelude::*};

use super::CLEAR;
use super::button::{BUTTON_RADIUS, FILL_TRANSITION_MS};
use super::interaction::{activation_key, button_activation_keys, focus};
use crate::theme::FluentTheme;

const LINK_GROUP: &str = "fluent-link-fill";

fn link_text(label: Prop<SharedString>) -> nsh_core::element::Text {
    text(label)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(14.0))
        .accessibility_elements_hidden(true)
}

fn hyperlink_fill(theme: FluentTheme) -> impl IntoElement {
    let palette = theme.palette;
    // WinUI keeps the foreground discrete and transitions only the fill layer.
    // A disabled link has no hover or pressed fill even when it is under the pointer.
    let disabled_background = format!(
        "group-disabled/{LINK_GROUP}:bg-[{}]! dark:group-disabled/{LINK_GROUP}:bg-[{}]!",
        CLEAR.light.to_hex(),
        CLEAR.dark.to_hex(),
    );
    view()
        .absolute()
        .inset_0()
        .rounded(px(BUTTON_RADIUS - 1.0))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(CLEAR)
        .group_hover_named(LINK_GROUP, move |style| style.bg(palette.subtle_fill_hover))
        .group_active_named(LINK_GROUP, move |style| {
            style.bg(palette.subtle_fill_pressed)
        })
        .app_class(Some(disabled_background.into()))
        .transition_colors()
        .duration(move || {
            if theme.reduced_motion() {
                0.0
            } else {
                FILL_TRANSITION_MS
            }
        })
        .ease_linear()
}

fn hyperlink_shell(
    accessibility_label: Prop<Option<SharedString>>,
    href: Prop<Option<SharedString>>,
    disabled: Prop<bool>,
    press: impl Fn() + 'static,
    content: impl IntoElement,
) -> impl Element + Styled {
    let theme = FluentTheme::current();
    let palette = theme.palette;
    let [rest, hover, pressed, inactive] = theme.hyperlink_foregrounds();
    let pending_key = signal(None::<Key>);
    effect(move || {
        if disabled.get() {
            pending_key.set(None);
        }
    });
    let activate = Rc::new(move || {
        // A pointer release can arrive after the control became disabled.
        if disabled.get_untracked() {
            return;
        }
        press();
        if let Some(href) = href.get_untracked() {
            drop(open_url(href.to_string()));
        }
    });
    let activate_on_release = Rc::clone(&activate);
    let activation_keys = button_activation_keys();

    // Use the same native pressable view as NSH Link. Key capture must be
    // installed on the mounted view alongside its native press listener.
    view()
        .disabled(disabled)
        .style_when(
            move || !disabled.get(),
            |style| style.cursor(Cursor::Pointer),
        )
        .role(AccessibilityRole::Link)
        .optional_label(accessibility_label)
        .on_press(move || activate())
        .relative()
        .group_named(LINK_GROUP)
        .min_h(px(32.0))
        .px(px(11.0))
        .pt(px(5.0))
        .pb(px(6.0))
        .rounded(px(BUTTON_RADIUS))
        .border_1()
        .border_color(CLEAR)
        .text_color(rest)
        .hover(move |style| style.text_color(hover))
        .active(move |style| style.text_color(pressed))
        .focus_visible(move |style| focus(style, palette))
        .disabled_style(move |style| style.text_color(inactive))
        .when(!palette.high_contrast, |link| {
            link.child(hyperlink_fill(theme))
        })
        .child(content)
        .capture_keys(KeyCapture::keys(activation_keys))
        .on_key_down(move |event: &KeyEvent| {
            if event.default_prevented
                && !event.repeat
                && pending_key.get_untracked().is_none()
                && !disabled.get_untracked()
                && let Some(key) = activation_key(event)
            {
                pending_key.set(Some(key));
            }
        })
        .on_key_up(move |event: &KeyEvent| {
            if let Some(key) = activation_key(event)
                && pending_key.get_untracked() == Some(key)
            {
                pending_key.set(None);
                activate_on_release();
            }
        })
        .on_blur(move || pending_key.set(None))
}

/// A hyperlink that looks and measures like WinUI's `HyperlinkButton`.
///
/// `label` is both the visible text and the accessible name. `href` is the single
/// destination, and `None` makes activation run only `press`. Enter and Space
/// activate once on release. The callback runs before the shell opens the URL.
pub fn fluent_hyperlink(
    label: impl Into<Prop<SharedString>>,
    href: impl Into<Prop<Option<SharedString>>>,
    disabled: impl Into<Prop<bool>>,
    press: impl Fn() + 'static,
) -> impl Element + Styled {
    let label = label.into();
    hyperlink_shell(
        Prop::bind(move || Some(label.get())),
        href.into(),
        disabled.into(),
        press,
        link_text(label),
    )
}

/// A hyperlink with custom content, for an icon or a label with an icon.
///
/// Supply the accessible name and use the `content` for the link's visuals.
/// The destination and activation follow the same rules as [`fluent_hyperlink`].
pub fn fluent_hyperlink_with(
    accessibility_label: impl Into<Prop<SharedString>>,
    href: impl Into<Prop<Option<SharedString>>>,
    disabled: impl Into<Prop<bool>>,
    press: impl Fn() + 'static,
    content: impl IntoElement,
) -> impl Element + Styled {
    let label = accessibility_label.into();
    hyperlink_shell(
        Prop::bind(move || Some(label.get())),
        href.into(),
        disabled.into(),
        press,
        content,
    )
}
