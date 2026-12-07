//! The ToggleSwitch specimen.
//!
//! WinUI Gallery's ToggleSwitch page has exactly two examples: a bare switch,
//! and one with a custom header and On/Off content paired with a ring that
//! spins while the switch is on. The readouts expose the checked value so the
//! probe can verify activation, not just pixels.

use fluent_nsh::{
    controls::{
        CheckboxState, fluent_checkbox, fluent_toggle_switch, fluent_toggle_switch_with_content,
    },
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

/// The Gallery pairs the switch with a `ProgressRing` at its default 32.
const RING_SIZE: f32 = 32.0;
const SPIN_MS: f32 = 900.0;

fn state(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

fn readout(palette: Palette, label: &'static str, value: Signal<bool>) -> impl IntoElement {
    text(move || format!("{label}: {}", state(value.get())))
        .text_size(px(14.0))
        .text_color(palette.muted)
}

/// A stand-in for the indeterminate `ProgressRing` the Gallery binds to the
/// switch: a half accent ring on a 32 DIP circle, spun by a looped rotation. It is decorative, so it is hidden from the accessibility tree and
/// stops under reduced motion.
fn progress_ring(active: Signal<bool>, palette: Palette, reduced_motion: bool) -> impl IntoElement {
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
        .rounded_full()
        .border_2()
        .border_color(AdaptiveColor::TRANSPARENT)
        .border_t_color(palette.accent_fill)
        .border_r_color(palette.accent_fill)
        .bind_rotate(&rotation)
        .opacity(move || if active.get() { 1.0_f32 } else { 0.0 })
        .accessibility_elements_hidden(true)
}

#[component]
fn ToggleSwitchSpecimen() -> impl IntoElement {
    let (theme, _appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "ToggleSwitch",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            let reduced_motion = FluentTheme::current().reduced_motion();
            let simple = signal(false);
            let disabled = signal(false);
            let work = signal(true);
            // Provide scrollable space for the platform touch arbitration
            // probe without adding a third example to the specimen.
            let touch_scroll = std::env::args_os().any(|arg| arg == "--touch-scroll-fixture");
            specimen(
                view()
                    .items_start()
                    .gap(px(24.0))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                fluent_toggle_switch(
                                    Prop::bind(|| None::<SharedString>),
                                    simple,
                                    disabled,
                                    move |on| simple.set(on),
                                )
                                // The Gallery's `AutomationProperties.Name`: a
                                // header-less switch still needs a name.
                                .accessibility_label(Prop::bind(|| {
                                    Some(SharedString::from("simple ToggleSwitch"))
                                })),
                            )
                            .child(readout(palette, "IsOn", simple))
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
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(fluent_toggle_switch_with_content(
                                Prop::bind(|| Some(SharedString::from("Toggle work"))),
                                Prop::bind(|| Some(SharedString::from("Working"))),
                                Prop::bind(|| Some(SharedString::from("Do work"))),
                                work,
                                false,
                                move |on| work.set(on),
                            ))
                            .child(progress_ring(work, palette, reduced_motion))
                            .child(readout(palette, "Toggle work", work)),
                    )
                    .when(touch_scroll, |specimen| {
                        specimen.child(view().h(px(850.0)).flex_shrink_0())
                    }),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<ToggleSwitchSpecimen>(),
        FluentAppOptions {
            title: "ToggleSwitch".to_owned(),
            app_id: "dev.fluent.nsh.showcase.toggle-switch".to_owned(),
            size: (900, 640),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
