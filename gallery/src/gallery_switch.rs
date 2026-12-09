//! Basic input → ToggleSwitch: the two examples WinUI Gallery's ToggleSwitch
//! page shows, written against Fluent NSH's public switch entries.

use nsh_core::{
    LineHeight,
    element::{ClipboardWrite, ImageSrc, svg},
    prelude::*,
};

use fluent_nsh::{
    controls::{
        ButtonAppearance, CheckboxState, fluent_button_with, fluent_checkbox, fluent_toggle_switch,
        fluent_toggle_switch_with_content,
    },
    theme::{FluentTheme, Palette},
};

// The Gallery's `AutomationProperties.Name` for the header-less switch.
const SIMPLE_NAME: &str = "simple ToggleSwitch";
const RING_SIZE: f32 = 32.0;
const SPIN_MS: f32 = 900.0;

const CHEVRON_ICON: &str = include_str!("../../assets/chevron-down-16-regular.svg");
const COPY_ICON: &str = include_str!("../../assets/clipboard-task-20-regular.svg");

/// The page's contents. The Gallery shell owns the heading, the scroll area
/// and its width, so this view only shows itself while ToggleSwitch is the
/// page.
pub(super) fn switch_page(active: impl Fn() -> bool + Copy + 'static, p: Palette) -> View {
    let hidden = move || !active();
    view()
        .w_full()
        .gap_4()
        .style_when(hidden, |style| style.hidden().invisible())
        .accessibility_elements_hidden(hidden)
        .child(intro(p))
        .child(simple_example(p))
        .child(custom_example(p))
}

fn intro(p: Palette) -> impl IntoElement {
    view().gap_2().child(
        text(
            "Use a ToggleSwitch to present two mutually exclusive options, like on and off, \
             where choosing an option takes effect immediately. A toggle switch should have a \
             single label; the two examples below are the ones WinUI Gallery shows.",
        )
        .text_size(px(14.0))
        .text_color(p.muted),
    )
}

fn example(
    title: &'static str,
    description: &'static str,
    p: Palette,
    body: impl IntoElement,
) -> impl IntoElement {
    view()
        .w_full()
        .gap_3()
        .p_4()
        .rounded(px(8.0))
        .border_1()
        .border_color(p.section_border)
        .bg(p.surface)
        .child(
            text(title)
                .role(AccessibilityRole::Header)
                .accessibility_level(2_u32)
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(14.0))
                .text_color(p.ink),
        )
        .child(text(description).text_size(px(14.0)).text_color(p.muted))
        .child(body)
}

/// The Gallery binds a `ProgressRing` to the switch's `IsOn`. Fluent NSH has
/// no ring yet, so this is a 32 DIP accent arc spun by a looped rotation: the
/// same default size and stroke as `ProgressRing`, and it stops entirely under
/// reduced motion.
fn progress_ring(active: Signal<bool>, p: Palette) -> impl IntoElement {
    let reduced_motion = FluentTheme::current().reduced_motion();
    let rotation = animated_value(0.0_f32);
    let run = stored(None::<Animation>);
    effect(move || {
        if let Some(animation) = run.replace(None) {
            animation.stop();
        }
        if active.get() && !reduced_motion {
            let spin = Animation::keyframes(
                &rotation,
                [Keyframe::at(0.0, 0.0_f32), Keyframe::at(1.0, 360.0)],
                KeyframeTiming::new(SPIN_MS)
                    .easing(Easing::Linear)
                    .infinite(),
            );
            spin.start();
            run.replace(Some(spin));
        } else {
            rotation.set(0.0);
        }
    });
    view()
        .size(px(RING_SIZE))
        .flex_none()
        .rounded_full()
        .border_2()
        .border_color(AdaptiveColor::TRANSPARENT)
        .border_t_color(p.accent_fill)
        .border_r_color(p.accent_fill)
        .bind_rotate(&rotation)
        .opacity(move || if active.get() { 1.0_f32 } else { 0.0 })
        .accessibility_elements_hidden(true)
}

fn simple_example(p: Palette) -> impl IntoElement {
    let on = signal(false);
    let disabled = signal(false);
    let snippet = move || simple_snippet(disabled.get());
    example(
        "A simple ToggleSwitch.",
        "The default switch, named for assistive technology because it has no header. The \
         option below disables it, as WinUI Gallery's example option does.",
        p,
        view()
            .gap_4()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap_4()
                    .child(
                        fluent_toggle_switch(
                            Prop::bind(|| None::<SharedString>),
                            on,
                            disabled,
                            move |checked| on.set(checked),
                        )
                        .accessibility_label(Prop::bind(|| Some(SharedString::from(SIMPLE_NAME)))),
                    )
                    .child(fluent_checkbox(
                        "Disable",
                        computed(move || {
                            if disabled.get() {
                                CheckboxState::Checked
                            } else {
                                CheckboxState::Unchecked
                            }
                        }),
                        false,
                        move |state| disabled.set(state == CheckboxState::Checked),
                    )),
            )
            .child(source_panel(
                "Toggle simple switch source code",
                "Copy simple switch source code",
                snippet,
                p,
            )),
    )
}

fn custom_example(p: Palette) -> impl IntoElement {
    let on = signal(true);
    let snippet = move || custom_snippet();
    example(
        "A ToggleSwitch with custom header and content.",
        "A header above the switch and the words Working and Do work in place of On and Off, \
         with a ring that spins while it is on — the same pairing as WinUI Gallery.",
        p,
        view()
            .gap_4()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(0.0))
                    .child(fluent_toggle_switch_with_content(
                        Prop::bind(|| Some(SharedString::from("Toggle work"))),
                        Prop::bind(|| Some(SharedString::from("Working"))),
                        Prop::bind(|| Some(SharedString::from("Do work"))),
                        on,
                        false,
                        move |checked| on.set(checked),
                    ))
                    .child(progress_ring(on, p)),
            )
            .child(source_panel(
                "Toggle custom content source code",
                "Copy custom content source code",
                snippet,
                p,
            )),
    )
}

/// Reveal the example and its Copy action together.
fn source_panel(
    toggle_label: &'static str,
    copy_label: &'static str,
    snippet: impl Fn() -> String + Copy + 'static,
    p: Palette,
) -> impl IntoElement {
    let open = signal(false);
    let trigger = element_ref();
    let status = signal("");
    let copy = move || {
        let answer = set_clipboard_text(snippet());
        spawn(async move {
            status.set(match answer.await {
                ClipboardWrite::Written => "Copied to the clipboard",
                ClipboardWrite::Requested => "Clipboard write requested",
                ClipboardWrite::Failed => "Could not write to the clipboard",
            });
        });
    };
    view()
        .w_full()
        .gap_2()
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap_2()
                .child(
                    view()
                        .element_ref(&trigger)
                        .role(AccessibilityRole::Button)
                        .label(toggle_label)
                        .accessibility_state(move || AccessibilityState {
                            expanded: Some(open.get()),
                            ..Default::default()
                        })
                        .on_press(move || {
                            if open.get() {
                                trigger.focus();
                            }
                            open.update(|open| *open = !*open);
                        })
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .min_h(px(32.0))
                        .px_2()
                        .rounded(px(4.0))
                        .border_1()
                        .border_color(AdaptiveColor::TRANSPARENT)
                        .text_color(p.ink)
                        .hover(move |style| {
                            let style = style.bg(p.hover);
                            if p.high_contrast {
                                style.border_color(p.focus)
                            } else {
                                style
                            }
                        })
                        .focus_visible(move |style| {
                            style
                                .outline(px(2.0))
                                .outline_offset(px(2.0))
                                .outline_color(if p.high_contrast { p.focus } else { p.ink })
                        })
                        .child(
                            view()
                                .flex_none()
                                .pointer_events(PointerEvents::None)
                                .rotate(Radians(-std::f32::consts::FRAC_PI_2))
                                .style_when(open, |style| style.rotate(Radians(0.0)))
                                .accessibility_elements_hidden(true)
                                .child(
                                    svg(ImageSrc::svg_markup(CHEVRON_ICON))
                                        .size(px(12.0))
                                        .flex_none(),
                                ),
                        )
                        .child(
                            text("Source code")
                                .text_size(px(14.0))
                                .accessibility_elements_hidden(true),
                        ),
                )
                .child(when(open, move || {
                    fluent_button_with(
                        copy_label.into(),
                        ButtonAppearance::Subtle,
                        false,
                        copy,
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                svg(ImageSrc::svg_markup(COPY_ICON))
                                    .size(px(16.0))
                                    .flex_none()
                                    .accessibility_elements_hidden(true),
                            )
                            .child(text("Copy").text_size(px(14.0))),
                    )
                    .px_2()
                    .min_w(px(88.0))
                }))
                .child(when(open, move || {
                    text(move || status.get())
                        .text_size(px(12.0))
                        .text_color(p.muted)
                })),
        )
        .child(when(open, move || {
            view()
                .w_full()
                .p_3()
                .rounded(px(4.0))
                .border_1()
                .border_color(p.section_border)
                .bg(p.canvas)
                .child(
                    text(snippet)
                        .font_family("Cascadia Mono")
                        .line_height(LineHeight::Multiple(1.45))
                        .text_size(px(12.0))
                        .text_color(p.ink),
                )
        }))
}

fn simple_snippet(disabled: bool) -> String {
    format!(
        r#"use fluent_nsh::controls::{{fluent_toggle_switch, fluent_checkbox, CheckboxState}};
use nsh_core::prelude::*;

fn example() -> impl IntoElement {{
    let on = signal(false);
    let disabled = signal({disabled});

    fluent_toggle_switch(
        Prop::bind(|| None::<SharedString>),
        on,
        disabled,
        move |checked| on.set(checked),
    )
    // The Gallery's `AutomationProperties.Name`.
    .accessibility_label(Prop::bind(|| Some(SharedString::from({SIMPLE_NAME:?}))))
}}
"#
    )
}

fn custom_snippet() -> String {
    r#"use fluent_nsh::controls::fluent_toggle_switch_with_content;
use nsh_core::prelude::*;

fn example() -> impl IntoElement {
    let on = signal(true);

    view()
        .flex_row()
        .items_center()
        .child(fluent_toggle_switch_with_content(
            Prop::bind(|| Some(SharedString::from("Toggle work"))),
            Prop::bind(|| Some(SharedString::from("Working"))),
            Prop::bind(|| Some(SharedString::from("Do work"))),
            on,
            false,
            move |checked| on.set(checked),
        ))
        // The Gallery's ProgressRing binds IsActive to the switch's IsOn.
        .child(progress_ring(on))
}
"#
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippets_use_the_public_entries() {
        assert!(simple_snippet(false).contains("fluent_toggle_switch("));
        assert!(simple_snippet(true).contains("let disabled = signal(true);"));
        assert!(custom_snippet().contains("fluent_toggle_switch_with_content("));
        assert!(custom_snippet().contains("\"Toggle work\""));
        assert!(custom_snippet().contains("\"Working\""));
        assert!(custom_snippet().contains("\"Do work\""));
    }
}
