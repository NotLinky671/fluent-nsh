//! The Expander specimen.
//!
//! WinUI Gallery's Expander page cases: a basic down-expanding header, an
//! upward-expanding header, a disabled header, one open on first paint, a long
//! header and content that wrap, a custom header visual with an explicit
//! accessible name, and nested Expanders for keyboard routing. Each case
//! exposes its value and change count as a readout so the probe can verify
//! activation, not just pixels.

use fluent_nsh::{
    controls::{ExpanderSettings, fluent_expander, fluent_expander_with_header},
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

const CASE_WIDTH: f32 = 520.0;
const LONG_WIDTH: f32 = 360.0;

fn readout(
    palette: Palette,
    label: &'static str,
    expanded: Signal<bool>,
    changes: Signal<u32>,
) -> impl IntoElement {
    text(move || {
        format!(
            "{label} readout: expanded={} changes={}",
            expanded.get(),
            changes.get()
        )
    })
    .text_size(px(12.0))
    .text_color(palette.muted)
}

fn body(palette: Palette, heading: &'static str, copy: &'static str) -> impl IntoElement {
    view()
        .flex_col()
        .gap(px(6.0))
        .child(text(heading).text_size(px(14.0)).text_color(palette.ink))
        .child(text(copy).text_size(px(14.0)).text_color(palette.muted))
}

fn basic(palette: Palette) -> impl IntoElement {
    let expanded = signal(false);
    let changes = signal(0_u32);
    view()
        .items_start()
        .gap(px(6.0))
        .child(
            view()
                .w(px(CASE_WIDTH))
                .child(fluent_expander(
                    "Basic Expander",
                    expanded,
                    ExpanderSettings::new(),
                    move |next| {
                        changes.update(|count| *count += 1);
                        expanded.set(next);
                    },
                    body(
                        palette,
                        "Basic content heading",
                        "This is the content of the basic Expander. It slides into view under the header and leaves again when the header is activated.",
                    ),
                )),
        )
        .child(readout(palette, "Basic Expander", expanded, changes))
}

fn up(palette: Palette) -> impl IntoElement {
    let expanded = signal(false);
    let changes = signal(0_u32);
    view()
        .items_start()
        .gap(px(6.0))
        .child(
            view()
                .w(px(CASE_WIDTH))
                .child(fluent_expander(
                    "Up Expander",
                    expanded,
                    ExpanderSettings::new().up(),
                    move |next| {
                        changes.update(|count| *count += 1);
                        expanded.set(next);
                    },
                    body(
                        palette,
                        "Up content heading",
                        "An upward Expander puts its content above the header and starts with the chevron pointing up.",
                    ),
                )),
        )
        .child(readout(palette, "Up Expander", expanded, changes))
}

fn disabled(palette: Palette) -> impl IntoElement {
    let expanded = signal(false);
    let changes = signal(0_u32);
    view()
        .items_start()
        .gap(px(6.0))
        .child(
            view()
                .w(px(CASE_WIDTH))
                .child(fluent_expander(
                    "Disabled Expander",
                    expanded,
                    ExpanderSettings::new().disabled(true),
                    move |next| {
                        changes.update(|count| *count += 1);
                        expanded.set(next);
                    },
                    body(
                        palette,
                        "Disabled content heading",
                        "The disabled Expander cannot be expanded by pointer, keyboard or accessibility action.",
                    ),
                )),
        )
        .child(readout(palette, "Disabled Expander", expanded, changes))
}

fn initially_open(palette: Palette) -> impl IntoElement {
    let expanded = signal(true);
    let changes = signal(0_u32);
    view()
        .items_start()
        .gap(px(6.0))
        .child(
            view()
                .w(px(CASE_WIDTH))
                .child(fluent_expander(
                    "Initially Open Expander",
                    expanded,
                    ExpanderSettings::new(),
                    move |next| {
                        changes.update(|count| *count += 1);
                        expanded.set(next);
                    },
                    body(
                        palette,
                        "Initially open content heading",
                        "IsExpanded starts true, so this content is visible on first paint with the chevron at its expanded pose.",
                    ),
                )),
        )
        .child(readout(palette, "Initially Open Expander", expanded, changes))
}

fn long(palette: Palette) -> impl IntoElement {
    let expanded = signal(false);
    let changes = signal(0_u32);
    view()
        .items_start()
        .gap(px(6.0))
        .child(
            view()
                .w(px(LONG_WIDTH))
                .child(fluent_expander(
                    "A long header that wraps onto a second line so the row grows past its 48 DIP minimum",
                    expanded,
                    ExpanderSettings::new(),
                    move |next| {
                        changes.update(|count| *count += 1);
                        expanded.set(next);
                    },
                    body(
                        palette,
                        "Long content heading",
                        "A longer paragraph wraps inside the 16 DIP content padding. The card keeps its rounded bottom corners and the header stays centred beside the chevron.",
                    ),
                )),
        )
        .child(readout(palette, "Long Header Expander", expanded, changes))
}

fn custom(palette: Palette) -> impl IntoElement {
    let expanded = signal(false);
    let changes = signal(0_u32);
    let header = view()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(view().size(px(12.0)).rounded_full().bg(palette.accent_fill))
        .child(
            text("Custom header visual")
                .text_size(px(14.0))
                .text_color(palette.ink),
        );
    view()
        .items_start()
        .gap(px(6.0))
        .child(
            view()
                .w(px(CASE_WIDTH))
                .child(fluent_expander_with_header(
                    "Custom Header Expander",
                    header,
                    expanded,
                    ExpanderSettings::new(),
                    move |next| {
                        changes.update(|count| *count += 1);
                        expanded.set(next);
                    },
                    body(
                        palette,
                        "Custom header content heading",
                        "A custom header visual sits inside the same header padding while the wrapper carries the accessible name.",
                    ),
                )),
        )
        .child(readout(palette, "Custom Header Expander", expanded, changes))
}

fn nested(palette: Palette) -> impl IntoElement {
    let outer = signal(true);
    let outer_changes = signal(0_u32);
    let inner = signal(false);
    let inner_changes = signal(0_u32);
    view()
        .items_start()
        .gap(px(6.0))
        .child(view().w(px(CASE_WIDTH)).child(fluent_expander(
            "Outer Expander",
            outer,
            ExpanderSettings::new(),
            move |next| {
                outer_changes.update(|count| *count += 1);
                outer.set(next);
            },
            view().flex_col().child(fluent_expander(
                "Inner Expander",
                inner,
                ExpanderSettings::new(),
                move |next| {
                    inner_changes.update(|count| *count += 1);
                    inner.set(next);
                },
                body(
                    palette,
                    "Inner content heading",
                    "Keyboard activation stays with the focused Expander, not its ancestors.",
                ),
            )),
        )))
        .child(readout(palette, "Outer Expander", outer, outer_changes))
        .child(readout(palette, "Inner Expander", inner, inner_changes))
}

#[component]
fn ExpanderSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "Expander",
        FluentWindowOptions::default(),
        theme,
        || {
            let palette = FluentTheme::current().palette();
            specimen(
                view()
                    .items_start()
                    .gap(px(20.0))
                    .child(basic(palette))
                    .child(up(palette))
                    .child(disabled(palette))
                    .child(initially_open(palette))
                    .child(long(palette))
                    .child(custom(palette))
                    .child(nested(palette)),
            )
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    // `--headless` runs the real window cloaked off screen, taskbar and
    // Alt+Tab (NSH headless mode) so automated review never occupies the
    // desktop, while drawing, input and pictures behave as on screen.
    let headless = std::env::args_os().skip(1).any(|arg| arg == "--headless");
    run_fluent_app(
        FluentAppRoot::of::<ExpanderSpecimen>(),
        FluentAppOptions {
            title: "Expander".to_owned(),
            app_id: "dev.fluent.nsh.showcase.expander".to_owned(),
            size: (900, 900),
            headless,
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
