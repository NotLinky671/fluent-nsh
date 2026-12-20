//! The NumberBox specimen.
//!
//! The first page walks the NumberBox the way WinUI Gallery does: a plain
//! field with inline spin buttons, an expression field, a caller-validated
//! field, a compact field whose buttons open in a flyout, a wrapping field,
//! an empty field, a disabled field and one without buttons. Every example
//! prints its Value. `--probe` swaps the page for the deterministic fixture
//! page `scripts/windows/smoke_number_box.py` drives.

use fluent_nsh::{
    controls::{NumberBoxSettings, NumberBoxValidationMode, fluent_number_box},
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme_with_appearance};
use nsh_core::prelude::*;

/// A number as the Output lines show it; `NaN` is WinUI's "no value".
fn shown(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_owned()
    } else if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{value}")
    }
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

/// A NumberBox fills the width its container gives it, so the Gallery's
/// 200 DIP fields get an explicit box.
fn framed(width: f32, field: impl IntoElement) -> impl IntoElement {
    view().w(px(width)).child(field)
}

fn gallery(palette: Palette) -> impl IntoElement {
    let simple = signal(10.0_f64);
    let expression = signal(12.0_f64);
    let validated = signal(50.0_f64);
    let refusals = signal(0_u32);
    let compact = signal(25.0_f64);
    let wrapped = signal(10.0_f64);
    let empty = signal(f64::NAN);
    let disabled = signal(42.0_f64);
    let plain = signal(7.0_f64);

    view()
        .w_full()
        .flex_col()
        .items_start()
        .gap(px(24.0))
        .child(card(
            palette,
            "A NumberBox with a spin button.",
            "The simplest NumberBox: a header, a placeholder, a range from 0 to 100 and the inline spin buttons. The arrows step by SmallChange (1) and stop at the bounds; the Output line shows the committed Value.",
            view()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(framed(
                    200.0,
                    fluent_number_box(
                        Prop::bind(|| Some(SharedString::from("NumberBox"))),
                        simple,
                        NumberBoxSettings::new()
                            .placeholder("Enter a number")
                            .range(0.0, 100.0)
                            .small_change(1.0)
                            .large_change(10.0)
                            .inline_spin_buttons(),
                        move |next| simple.set(next),
                    ),
                ))
                .child(output(palette, move || {
                    format!("NumberBox.Value = {}", shown(simple.get()))
                })),
        ))
        .child(card(
            palette,
            "A NumberBox that accepts an expression.",
            "With AcceptsExpression the text may be an expression such as (1 + 2) * 3 or 2 ^ 5. It is evaluated when committed with Enter, focus loss or a spin step; invalid text reverts to the last value and an out-of-range result clamps to the range when ValidationMode is InvalidInputOverwritten.",
            view()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(framed(
                    260.0,
                    fluent_number_box(
                        Prop::bind(|| Some(SharedString::from("Expression"))),
                        expression,
                        NumberBoxSettings::new()
                            .placeholder("Enter an expression")
                            .range(0.0, 100.0)
                            .accepts_expression(true)
                            .inline_spin_buttons(),
                        move |next| expression.set(next),
                    ),
                ))
                .child(output(palette, move || {
                    format!("Expression.Value = {}", shown(expression.get()))
                })),
        ))
        .child(card(
            palette,
            "A NumberBox that validates in the change callback.",
            "ValidationMode.Disabled leaves every parsed number to the caller, including values outside the range, and keeps both spin buttons enabled. This example accepts 0 to 100 and counts the proposals it refuses; when a proposal is not applied the field falls back to the caller's value.",
            view()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(framed(
                    260.0,
                    fluent_number_box(
                        Prop::bind(|| Some(SharedString::from("Validation"))),
                        validated,
                        NumberBoxSettings::new()
                            .placeholder("0 to 100")
                            .range(0.0, 100.0)
                            .inline_spin_buttons()
                            .validation_mode(NumberBoxValidationMode::Disabled),
                        move |next| {
                            if (0.0..=100.0).contains(&next) {
                                validated.set(next);
                            } else {
                                refusals.set(refusals.get() + 1);
                            }
                        },
                    ),
                ))
                .child(output(palette, move || {
                    format!("Validation.Value = {}", shown(validated.get()))
                }))
                .child(output(palette, move || {
                    format!("Refused proposals = {}", refusals.get())
                })),
        ))
        .child(card(
            palette,
            "A compact NumberBox.",
            "The compact placement keeps a small indicator in the field. While the field has focus the two 36 DIP spin buttons open in a flyout under its right edge, stepped by SmallChange (0.5 here). A press outside the field closes the flyout; Escape reverts the text to the current value.",
            view()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(framed(
                    200.0,
                    fluent_number_box(
                        Prop::bind(|| Some(SharedString::from("Compact"))),
                        compact,
                        NumberBoxSettings::new()
                            .placeholder("Enter a number")
                            .range(0.0, 100.0)
                            .small_change(0.5)
                            .compact_spin_buttons(),
                        move |next| compact.set(next),
                    ),
                ))
                .child(output(palette, move || {
                    format!("Compact.Value = {}", shown(compact.get()))
                })),
        ))
        .child(card(
            palette,
            "A NumberBox that wraps.",
            "With IsWrapEnabled stepping past the maximum lands on the minimum and stepping below the minimum lands on the maximum. Here the range is 0 to 10, SmallChange is 1 and LargeChange is 5; both buttons stay enabled at the bounds. Without wrapping the buttons disable at the bound they cannot pass.",
            view()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(framed(
                    200.0,
                    fluent_number_box(
                        Prop::bind(|| Some(SharedString::from("Wrap"))),
                        wrapped,
                        NumberBoxSettings::new()
                            .placeholder("0 to 10")
                            .range(0.0, 10.0)
                            .small_change(1.0)
                            .large_change(5.0)
                            .wrap(true)
                            .inline_spin_buttons(),
                        move |next| wrapped.set(next),
                    ),
                ))
                .child(output(palette, move || {
                    format!("Wrap.Value = {}", shown(wrapped.get()))
                })),
        ))
        .child(card(
            palette,
            "An empty NumberBox.",
            "Value = NaN is WinUI's missing value: the field is empty and shows PlaceholderText, and both spin buttons are disabled while there is no value. Type 8 and press Enter, or clear the text and commit it, to move between a number and NaN.",
            view()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(framed(
                    200.0,
                    fluent_number_box(
                        Prop::bind(|| Some(SharedString::from("Empty"))),
                        empty,
                        NumberBoxSettings::new()
                            .placeholder("Enter a number")
                            .range(0.0, 100.0)
                            .inline_spin_buttons(),
                        move |next| empty.set(next),
                    ),
                ))
                .child(output(palette, move || {
                    format!("Empty.Value = {}", shown(empty.get()))
                })),
        ))
        .child(card(
            palette,
            "A disabled NumberBox.",
            "A disabled field keeps its value and its text, but takes no focus, no typing, no wheel and no spin step; the buttons and the field use the disabled brushes.",
            view()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(framed(
                    200.0,
                    fluent_number_box(
                        Prop::bind(|| Some(SharedString::from("Disabled"))),
                        disabled,
                        NumberBoxSettings::new()
                            .placeholder("Enter a number")
                            .range(0.0, 100.0)
                            .inline_spin_buttons()
                            .disabled(true),
                        move |next| disabled.set(next),
                    ),
                ))
                .child(output(palette, move || {
                    format!("Disabled.Value = {}", shown(disabled.get()))
                })),
        ))
        .child(card(
            palette,
            "A NumberBox with no buttons.",
            "SpinButtonPlacementMode.Hidden shows neither spin buttons nor an indicator. ArrowUp and ArrowDown step by SmallChange, PageUp and PageDown by LargeChange, and the wheel steps a focused field.",
            view()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(framed(
                    200.0,
                    fluent_number_box(
                        Prop::bind(|| Some(SharedString::from("Plain"))),
                        plain,
                        NumberBoxSettings::new()
                            .placeholder("Enter a number")
                            .range(0.0, 100.0),
                        move |next| plain.set(next),
                    ),
                ))
                .child(output(palette, move || {
                    format!("Plain.Value = {}", shown(plain.get()))
                })),
        ))
}

/// One deterministic field `smoke_number_box.py` drives: the field above a
/// readout with its Value and how often `change` was called.
fn probe_cell(
    palette: Palette,
    header: &'static str,
    value: Signal<f64>,
    proposed: Signal<u32>,
    settings: NumberBoxSettings,
    change: impl Fn(f64) + 'static,
) -> impl IntoElement {
    view()
        .w(px(400.0))
        .flex_col()
        .gap(px(4.0))
        .child(fluent_number_box(
            Prop::bind(move || Some(SharedString::from(header))),
            value,
            settings,
            change,
        ))
        .child(
            text(move || {
                format!(
                    "{header}.Value = {}; change calls = {}",
                    shown(value.get()),
                    proposed.get()
                )
            })
            .text_size(px(12.0))
            .text_color(palette.muted),
        )
}

fn probe_page(palette: Palette) -> impl IntoElement {
    let inline = signal(50.0_f64);
    let inline_calls = signal(0_u32);
    let expression = signal(12.0_f64);
    let expression_calls = signal(0_u32);
    let validation = signal(50.0_f64);
    let validation_calls = signal(0_u32);
    let compact = signal(50.0_f64);
    let compact_calls = signal(0_u32);
    let wrapped = signal(10.0_f64);
    let wrapped_calls = signal(0_u32);
    let disabled = signal(5.0_f64);
    let disabled_calls = signal(0_u32);
    let empty = signal(f64::NAN);
    let empty_calls = signal(0_u32);
    let rejected = signal(20.0_f64);
    let rejected_calls = signal(0_u32);
    let steps = signal(10.5_f64);
    let steps_calls = signal(0_u32);
    let plain = signal(7.0_f64);
    let plain_calls = signal(0_u32);

    view().w_full().flex_col().gap(px(20.0)).child(
        view()
            .w_full()
            .flex_row()
            .flex_wrap()
            .gap(px(24.0))
            .child(probe_cell(
                palette,
                "Inline",
                inline,
                inline_calls,
                NumberBoxSettings::new()
                    .placeholder("Enter a number")
                    .range(0.0, 100.0)
                    .small_change(1.0)
                    .large_change(10.0)
                    .inline_spin_buttons(),
                move |next| {
                    inline_calls.set(inline_calls.get() + 1);
                    inline.set(next);
                },
            ))
            .child(probe_cell(
                palette,
                "Expression",
                expression,
                expression_calls,
                NumberBoxSettings::new()
                    .placeholder("Enter an expression")
                    .range(0.0, 100.0)
                    .accepts_expression(true)
                    .inline_spin_buttons(),
                move |next| {
                    expression_calls.set(expression_calls.get() + 1);
                    expression.set(next);
                },
            ))
            .child(probe_cell(
                palette,
                "Validation",
                validation,
                validation_calls,
                NumberBoxSettings::new()
                    .placeholder("0 to 100")
                    .range(0.0, 100.0)
                    .inline_spin_buttons()
                    .validation_mode(NumberBoxValidationMode::Disabled),
                move |next| {
                    validation_calls.set(validation_calls.get() + 1);
                    if (0.0..=100.0).contains(&next) {
                        validation.set(next);
                    }
                },
            ))
            .child(probe_cell(
                palette,
                "Compact",
                compact,
                compact_calls,
                NumberBoxSettings::new()
                    .placeholder("Enter a number")
                    .range(0.0, 100.0)
                    .small_change(0.5)
                    .compact_spin_buttons(),
                move |next| {
                    compact_calls.set(compact_calls.get() + 1);
                    compact.set(next);
                },
            ))
            .child(probe_cell(
                palette,
                "Wrap",
                wrapped,
                wrapped_calls,
                NumberBoxSettings::new()
                    .placeholder("0 to 10")
                    .range(0.0, 10.0)
                    .small_change(1.0)
                    .large_change(5.0)
                    .wrap(true)
                    .inline_spin_buttons(),
                move |next| {
                    wrapped_calls.set(wrapped_calls.get() + 1);
                    wrapped.set(next);
                },
            ))
            .child(probe_cell(
                palette,
                "Disabled",
                disabled,
                disabled_calls,
                NumberBoxSettings::new()
                    .placeholder("Enter a number")
                    .range(0.0, 100.0)
                    .inline_spin_buttons()
                    .disabled(true),
                move |next| {
                    disabled_calls.set(disabled_calls.get() + 1);
                    disabled.set(next);
                },
            ))
            .child(probe_cell(
                palette,
                "Empty",
                empty,
                empty_calls,
                NumberBoxSettings::new()
                    .placeholder("Enter a number")
                    .range(0.0, 100.0)
                    .inline_spin_buttons(),
                move |next| {
                    empty_calls.set(empty_calls.get() + 1);
                    empty.set(next);
                },
            ))
            .child(probe_cell(
                palette,
                "Rejected",
                rejected,
                rejected_calls,
                NumberBoxSettings::new()
                    .placeholder("Enter a number")
                    .range(0.0, 100.0)
                    .inline_spin_buttons(),
                move |next| {
                    rejected_calls.set(rejected_calls.get() + 1);
                    let _ = next;
                },
            ))
            .child(probe_cell(
                palette,
                "StepSizes",
                steps,
                steps_calls,
                NumberBoxSettings::new()
                    .placeholder("Enter a number")
                    .range(0.0, 100.0)
                    .small_change(0.5)
                    .large_change(25.0)
                    .inline_spin_buttons(),
                move |next| {
                    steps_calls.set(steps_calls.get() + 1);
                    steps.set(next);
                },
            ))
            .child(probe_cell(
                palette,
                "Plain",
                plain,
                plain_calls,
                NumberBoxSettings::new()
                    .placeholder("Enter a number")
                    .range(0.0, 100.0),
                move |next| {
                    plain_calls.set(plain_calls.get() + 1);
                    plain.set(next);
                },
            )),
    )
}

#[component]
fn NumberBoxSpecimen() -> impl IntoElement {
    let (theme, _appearance) = specimen_theme_with_appearance();
    fluent_window(
        "main",
        "NumberBox",
        FluentWindowOptions::default(),
        theme,
        move || {
            let palette = FluentTheme::current().palette();
            if std::env::args().any(|arg| arg == "--probe") {
                return probe_page(palette).into_element();
            }
            specimen(gallery(palette)).into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<NumberBoxSpecimen>(),
        FluentAppOptions {
            title: "NumberBox".to_owned(),
            app_id: "dev.fluent.nsh.showcase.number-box".to_owned(),
            size: (1040, 1000),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
