//! The Slider specimen.
//!
//! It follows WinUI Gallery's Slider page: four examples — a bare slider, one
//! with a range and a step, one with outside tick marks next to a Snap to
//! choice, and a vertical one — each with the Gallery's `Output` line. A second
//! section adds the disabled slider and one slider per tick placement, so the
//! probe can check every template branch, and every slider carries a readout
//! the probe parses.

use fluent_nsh::{
    controls::{
        SliderSettings, SliderSnapTo, SliderTickPlacement, fluent_radio, fluent_radio_buttons,
        fluent_slider, fluent_slider_with_commit,
    },
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_base::number_input;
use nsh_core::{element::StyleRefinement, prelude::*};

/// A `Double` as WinUI Gallery's `Output` line shows it.
fn shown(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value}")
    }
}

fn named(label: &'static str) -> impl Fn() -> Option<SharedString> + Copy + 'static {
    move || Some(SharedString::from(label))
}

/// One Gallery example card: the sample title, the description under it and
/// the sample itself.
fn card(
    palette: Palette,
    title: &'static str,
    description: &'static str,
    body: impl IntoElement,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(12.0))
        .p(px(16.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(palette.section_border)
        .bg(palette.surface)
        .child(text(title).text_size(px(14.0)).text_color(palette.ink))
        .child(
            text(description)
                .text_size(px(14.0))
                .text_color(palette.muted),
        )
        .child(body)
}

/// The Gallery's `Output` row: a muted caption and the live value.
fn output(palette: Palette, line: impl Fn() -> String + Copy + 'static) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(text("Output").text_size(px(12.0)).text_color(palette.muted))
        .child(text(line).text_size(px(14.0)).text_color(palette.ink))
}

/// A slider fills the width its container gives it, as WinUI's default
/// `HorizontalAlignment="Stretch"` does, so every sample gets an explicit box —
/// the Gallery's 200, 290 and 100 DIP sizes.
fn framed(width: f32, height: Option<f32>, slider: impl IntoElement) -> impl IntoElement {
    let frame = view().w(px(width));
    let frame = match height {
        Some(height) => frame.h(px(height)),
        None => frame,
    };
    frame.child(slider)
}

/// One slider of the second section: the slider above its readout.
fn row(
    palette: Palette,
    width: f32,
    slider: impl IntoElement,
    line: impl Fn() -> String + Copy + 'static,
) -> impl IntoElement {
    view()
        .flex_col()
        .items_start()
        .gap(px(4.0))
        .child(framed(width, None, slider))
        .child(output(palette, line))
}

/// The live NumberBox options in WinUI Gallery's second example.
fn number_option(
    palette: Palette,
    label: &'static str,
    value: Signal<f64>,
    minimum: Option<f64>,
) -> impl IntoElement {
    let button = |style: StyleRefinement| {
        style
            .w(px(24.0))
            .h(px(30.0))
            .items_center()
            .justify_center()
            .rounded(px(4.0))
    };
    let glyph = |symbol| text(symbol).text_size(px(14.0)).text_color(palette.ink);
    view()
        .w(px(120.0))
        .flex_col()
        .gap(px(4.0))
        .child(text(label).text_size(px(12.0)).text_color(palette.muted))
        .child(
            number_input()
                .value(Prop::bind(move || Some(value.get())))
                .min(minimum)
                .accessibility_label(Prop::bind(named(label)))
                .flex_row()
                .items_center()
                .rounded(px(4.0))
                .border_1()
                .border_color(palette.border)
                .bg(palette.control_fill)
                .input_style(|style| {
                    style
                        .flex_1()
                        .min_w(px(0.0))
                        .h(px(30.0))
                        .text_size(px(14.0))
                        .text_color(palette.ink)
                        .text_center()
                })
                .decrement_button_style(button)
                .increment_button_style(button)
                .decrement_button(glyph("−"))
                .increment_button(glyph("+"))
                .on_change(move |next: &Option<f64>| {
                    if let Some(next) = *next {
                        value.set(next);
                    }
                }),
        )
}

fn range_example(palette: Palette) -> impl IntoElement {
    let value = signal(800.0_f64);
    let minimum = signal(500.0_f64);
    let maximum = signal(1000.0_f64);
    let step = signal(10.0_f64);
    let small = signal(10.0_f64);
    let shown_value = move || {
        let (min, max) = (minimum.get(), maximum.get());
        value.get().clamp(min.min(max), min.max(max))
    };
    card(
        palette,
        "A Slider with a range and steps.",
        "Change the bounds, the pointer step or the amount a direction key moves the Slider.",
        view()
            .w_full()
            .flex_row()
            .flex_wrap()
            .items_start()
            .gap(px(16.0))
            .child(
                view()
                    .flex_col()
                    .items_start()
                    .gap(px(12.0))
                    .child(framed(
                        200.0,
                        None,
                        fluent_slider(
                            Prop::bind(|| Some(SharedString::from("Control header"))),
                            Prop::bind(shown_value),
                            SliderSettings::new()
                                .range(minimum, maximum)
                                // A draft below the field's minimum must not reset its caret.
                                .step(Prop::bind(move || step.get().max(1.0)))
                                .small_change(small),
                            move |next| value.set(next),
                        )
                        .optional_label(Prop::bind(named("Slider2"))),
                    ))
                    .child(output(palette, move || {
                        format!("Slider2.Value = {}", shown(shown_value()))
                    })),
            )
            .child(
                view()
                    .flex_1()
                    .min_w(px(260.0))
                    .flex_row()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(number_option(palette, "Minimum", minimum, None))
                    .child(number_option(palette, "Maximum", maximum, None))
                    .child(number_option(palette, "StepFrequency", step, Some(1.0)))
                    .child(number_option(palette, "SmallChange", small, None)),
            ),
    )
}

/// Opt-in native regressions without adding fixtures to the visible examples.
fn tick_fixtures(palette: Palette) -> impl IntoElement {
    let sample = |name: &'static str, min: f64, max: f64, vertical: bool, accept: bool| {
        let value = signal(min);
        let changes = signal(0_u32);
        let commits = signal(0_u32);
        let settings = SliderSettings::new()
            .range(min, max)
            .step(4.0) // Deliberately distinct from the visible tick interval.
            .tick_marks(10.0, SliderTickPlacement::Outside)
            .snaps_to(SliderSnapTo::Ticks);
        // Ten DIP per unit of travel, plus the 18 DIP thumb box.
        let (width, height, settings) = if vertical {
            (100.0, Some(218.0), settings.vertical())
        } else {
            (248.0, None, settings)
        };
        view()
            .flex_col()
            .items_start()
            .gap(px(4.0))
            .child(framed(
                width,
                height,
                fluent_slider_with_commit(
                    None::<SharedString>,
                    value,
                    settings,
                    move |next| {
                        if accept {
                            value.set(next);
                        }
                        changes.set(changes.get() + 1);
                    },
                    move |_| commits.set(commits.get() + 1),
                )
                .optional_label(Prop::bind(named(name))),
            ))
            .child(output(palette, move || {
                format!(
                    "{name}.Value = {} changes={} commits={}",
                    shown(value.get()),
                    changes.get(),
                    commits.get()
                )
            }))
    };
    specimen(
        view()
            .items_start()
            .gap(px(16.0))
            .child(sample("Horizontal ticks", 3.0, 26.0, false, true))
            .child(sample("Vertical ticks", -3.0, 17.0, true, true))
            .child(sample("Rejected ticks", 3.0, 26.0, false, false)),
    )
}

fn lifecycle_fixtures(palette: Palette) -> impl IntoElement {
    let disabled = signal(false);
    let visible = signal(true);
    let first = (signal(0.0_f64), signal(0_u32), signal(0_u32));
    let second = (signal(0.0_f64), signal(0_u32), signal(0_u32));
    let first_name = "Disable during drag";
    let second_name = "Remove on commit";
    let readout = |name, (value, changes, commits): (Signal<f64>, Signal<u32>, Signal<u32>)| {
        move || {
            format!(
                "{name}.Value = {} changes={} commits={}",
                shown(value.get()),
                changes.get(),
                commits.get()
            )
        }
    };
    specimen(
        view()
            .items_start()
            .gap(px(16.0))
            .child(row(
                palette,
                200.0,
                fluent_slider_with_commit(
                    None::<SharedString>,
                    first.0,
                    SliderSettings::new().disabled(disabled),
                    move |next| {
                        first.0.set(next);
                        first.1.set(first.1.get() + 1);
                        disabled.set(true);
                    },
                    move |_| first.2.set(first.2.get() + 1),
                )
                .optional_label(Prop::bind(named(first_name))),
                readout(first_name, first),
            ))
            .child(when(visible, move || {
                framed(
                    200.0,
                    None,
                    fluent_slider_with_commit(
                        None::<SharedString>,
                        second.0,
                        SliderSettings::new(),
                        move |next| {
                            second.0.set(next);
                            second.1.set(second.1.get() + 1);
                        },
                        move |_| {
                            second.2.set(second.2.get() + 1);
                            visible.set(false);
                        },
                    )
                    .optional_label(Prop::bind(named(second_name))),
                )
            }))
            .child(output(palette, readout(second_name, second))),
    )
}

#[component]
fn SliderSpecimen() -> impl IntoElement {
    let (theme, _appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "Slider",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            if std::env::args().any(|arg| arg == "--probe-lifecycle") {
                return lifecycle_fixtures(palette).into_element();
            }
            if std::env::args().any(|arg| arg == "--probe-ticks") {
                return tick_fixtures(palette).into_element();
            }
            let simple = signal(0.0_f64);
            let changes = signal(0_u32);
            let commits = signal(0_u32);
            let ticks = signal(40.0_f64);
            let snaps = signal(SliderSnapTo::StepValues);
            let vertical = signal(0.0_f64);
            let disabled = signal(40.0_f64);
            specimen(
                view()
                    .items_start()
                    .gap(px(24.0))
                    .child(card(
                        palette,
                        "A simple Slider.",
                        "The simplest slider: no options, so it runs from 0 to 100 in steps of 1.",
                        view()
                            .flex_col()
                            .items_start()
                            .gap(px(12.0))
                            .child(framed(
                                200.0,
                                None,
                                fluent_slider_with_commit(
                                    Prop::bind(|| None::<SharedString>),
                                    simple,
                                    SliderSettings::new(),
                                    move |next| {
                                        simple.set(next);
                                        changes.set(changes.get() + 1);
                                    },
                                    move |next| {
                                        simple.set(next);
                                        commits.set(commits.get() + 1);
                                    },
                                )
                                .optional_label(Prop::bind(named("Slider1"))),
                            ))
                            .child(output(palette, move || {
                                format!(
                                    "Slider1.Value = {} changes={} commits={}",
                                    shown(simple.get()),
                                    changes.get(),
                                    commits.get()
                                )
                            })),
                    ))
                    .child(range_example(palette))
                    .child(card(
                        palette,
                        "A Slider with tick marks.",
                        "A tick every 20 across the 0 to 100 range, drawn outside the track on both \
                         sides. Snap to picks what the value lands on: the step frequency, or the \
                         tick marks.",
                        view()
                            .flex_col()
                            .items_start()
                            .gap(px(16.0))
                            .child(framed(
                                290.0,
                                None,
                                fluent_slider(
                                    Prop::bind(|| None::<SharedString>),
                                    ticks,
                                    SliderSettings::new()
                                        .tick_marks(20.0, SliderTickPlacement::Outside)
                                        .snaps_to(snaps),
                                    move |next| ticks.set(next),
                                )
                                .optional_label(Prop::bind(named("Slider3"))),
                            ))
                            .child(fluent_radio_buttons(
                                "Snaps to:",
                                [
                                    fluent_radio(
                                        "StepValues",
                                        Prop::bind(move || snaps.get() == SliderSnapTo::StepValues),
                                        false,
                                        move || snaps.set(SliderSnapTo::StepValues),
                                    ),
                                    fluent_radio(
                                        "Ticks",
                                        Prop::bind(move || snaps.get() == SliderSnapTo::Ticks),
                                        false,
                                        move || snaps.set(SliderSnapTo::Ticks),
                                    ),
                                ],
                            ))
                            .child(output(palette, move || {
                                format!("Slider3.Value = {}", shown(ticks.get()))
                            })),
                    ))
                    .child(card(
                        palette,
                        "A vertical Slider.",
                        "The same slider turned on its side, 100 by 100 DIP: the range runs from -50 \
                         at the bottom to 50 at the top, a tick every 10 outside the track.",
                        view()
                            .flex_col()
                            .items_start()
                            .gap(px(12.0))
                            .child(framed(
                                100.0,
                                Some(100.0),
                                fluent_slider(
                                    Prop::bind(|| None::<SharedString>),
                                    vertical,
                                    SliderSettings::new()
                                        .range(-50.0, 50.0)
                                        .tick_marks(10.0, SliderTickPlacement::Outside)
                                        .vertical(),
                                    move |next| vertical.set(next),
                                )
                                .optional_label(Prop::bind(named("Slider4"))),
                            ))
                            .child(output(palette, move || {
                                format!("Slider4.Value = {}", shown(vertical.get()))
                            })),
                    ))
                    .child(view().w_full().h(px(1.0)).bg(palette.section_border))
                    .child(
                        text("Every tick placement, and a disabled slider.")
                            .text_size(px(14.0))
                            .text_color(palette.ink),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_start()
                            .gap(px(24.0))
                            .child(placement(
                                palette,
                                "Slider6 none",
                                SliderTickPlacement::None,
                            ))
                            .child(placement(
                                palette,
                                "Slider7 top left",
                                SliderTickPlacement::TopLeft,
                            ))
                            .child(placement(
                                palette,
                                "Slider8 inline",
                                SliderTickPlacement::Inline,
                            ))
                            .child(placement(
                                palette,
                                "Slider9 bottom right",
                                SliderTickPlacement::BottomRight,
                            )),
                    )
                    .child(row(
                        palette,
                        200.0,
                        fluent_slider(
                            Prop::bind(|| None::<SharedString>),
                            disabled,
                            SliderSettings::new().disabled(true),
                            move |next| disabled.set(next),
                        )
                        .optional_label(Prop::bind(named("Slider5"))),
                        move || format!("Slider5.Value = {}", shown(disabled.get())),
                    )),
            )
            .into_element()
        },
    )
}

/// One slider per `TickPlacement`, so the probe can see where the ticks land.
fn placement(
    palette: Palette,
    label: &'static str,
    placement: SliderTickPlacement,
) -> impl IntoElement {
    let value = signal(30.0_f64);
    row(
        palette,
        120.0,
        fluent_slider(
            Prop::bind(|| None::<SharedString>),
            value,
            SliderSettings::new().tick_marks(10.0, placement),
            move |next| value.set(next),
        )
        .optional_label(Prop::bind(named(label))),
        move || format!("{label}.Value = {}", shown(value.get())),
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<SliderSpecimen>(),
        FluentAppOptions {
            title: "Slider".to_owned(),
            app_id: "dev.fluent.nsh.showcase.slider".to_owned(),
            size: (1040, 1000),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
