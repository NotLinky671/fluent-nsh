//! Inline switch backed by the native NSH switch, separate from ToggleSwitch.

use nsh_core::prelude::*;

use super::CLEAR;
use super::interaction::focus;
use crate::theme::{FluentTheme, Palette};

/// A default-size switch with a static inline label. The callback requests the
/// opposite of the supplied value. For a reactive optional header, On/Off text,
/// drag preview and a concrete `nsh_base::ToggleElement`, use [`fluent_toggle_switch`](super::fluent_toggle_switch).
pub fn fluent_switch(
    label: &'static str,
    checked: impl Into<Prop<bool>>,
    disabled: impl Into<Prop<bool>>,
    change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let palette = FluentTheme::current().palette;
    let checked = checked.into();
    let disabled = disabled.into();
    nsh_base::switch()
        .accessibility_label(label)
        .checked(checked)
        .disabled(disabled)
        .on_change(move |checked: &bool| change(*checked))
        .min_h(px(32.0))
        .flex_row()
        .items_center()
        .gap_2()
        .px_1()
        .rounded(px(4.0))
        .focus_visible(move |s| focus(s, palette))
        .track_style(move |s| {
            s.w(px(40.0))
                .h(px(20.0))
                .flex_shrink_0()
                .rounded_full()
                .border_1()
                .p(px(2.0))
                .bg(move || {
                    if disabled.get() {
                        palette.disabled_surface
                    } else if checked.get() {
                        palette.action
                    } else {
                        CLEAR
                    }
                })
                .border_color(move || {
                    if disabled.get() {
                        palette.disabled_text
                    } else if checked.get() {
                        palette.action
                    } else {
                        palette.muted
                    }
                })
        })
        .thumb_style(move |s| {
            s.size(px(14.0))
                .flex_shrink_0()
                .rounded_full()
                .bg(move || {
                    if disabled.get() {
                        palette.disabled_text
                    } else if checked.get() {
                        palette.action_text
                    } else {
                        palette.muted
                    }
                })
                .checked(|s| s.translate_x(px(20.0)))
        })
        .child(control_label(label, palette, disabled))
}

fn control_label(label: &'static str, palette: Palette, disabled: Prop<bool>) -> impl IntoElement {
    text(label)
        .text_size(px(14.0))
        .text_color(move || {
            if disabled.get() {
                palette.disabled_text
            } else {
                palette.ink
            }
        })
        .accessibility_elements_hidden(true)
}
