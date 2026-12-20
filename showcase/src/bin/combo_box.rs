//! The ComboBox specimen.
//!
//! WinUI Gallery's ComboBox page: choosing a color paints the swatch, choosing
//! a font sets the preview's family, and choosing a font size sets its size.

use fluent_nsh::{
    controls::fluent_combo_box,
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_base::SelectItem;
use nsh_core::prelude::*;

const COLORS: [(&str, &str, u32); 4] = [
    ("Blue", "Blue", 0x0000ff),
    ("Green", "Green", 0x008000),
    ("Red", "Red", 0xff0000),
    ("Yellow", "Yellow", 0xffff00),
];

const FONTS: [&str; 6] = [
    "Segoe UI",
    "Arial",
    "Calibri",
    "Consolas",
    "Georgia",
    "Times New Roman",
];

const SIZES: [u32; 14] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72];

fn options(values: impl IntoIterator<Item = (String, String)>) -> Vec<SelectItem> {
    values
        .into_iter()
        .map(|(value, title)| SelectItem::new(value, title))
        .collect()
}

/// The gallery's first case: the swatch takes the chosen color.
fn color_sample(palette: Palette) -> impl IntoElement {
    let edge_cases = std::env::args().any(|arg| arg == "--edge-cases");
    let chosen = signal((!edge_cases).then(|| SharedString::from("Blue")));
    let disabled = signal(false);
    let proposals = signal(0_u32);
    if edge_cases {
        effect(move || {
            on_key_with(
                "f2",
                KeyOptions {
                    when: nsh_core::keymap::When::Always,
                    repeat: false,
                    ..Default::default()
                },
                move |_| disabled.set(!disabled.get_untracked()),
            );
        });
    }
    let items = if edge_cases {
        vec![
            SelectItem::new("Blue", "Blue").group("Cool"),
            SelectItem::new("Green", "Green").group("Cool"),
            SelectItem::new("Red", "Red").group("Warm"),
        ]
    } else {
        options(
            COLORS
                .iter()
                .map(|(value, title, _)| (value.to_string(), title.to_string())),
        )
    };
    let swatch = computed(move || {
        let value = chosen.get()?;
        COLORS
            .iter()
            .find(|(value_key, _, _)| *value_key == value.as_ref())
            .map(|(_, _, rgb)| *rgb)
    });
    view()
        .gap_3()
        .child(view().w(px(200.0)).child(fluent_combo_box(
            "Colors",
            "Pick a color",
            items,
            computed(move || chosen.get()),
            disabled,
            move |value| {
                if edge_cases {
                    proposals.update(|n| *n += 1);
                    if value == "Green" {
                        return;
                    }
                }
                chosen.set(Some(value));
            },
        )))
        .when(edge_cases, |v| {
            v.child(text(move || {
                format!(
                    "F2: disable / Green rejected / proposals: {}",
                    proposals.get()
                )
            }))
            .child(view().w(px(200.0)).child(fluent_combo_box(
                "Empty",
                "No colors",
                Vec::<SelectItem>::new(),
                None::<SharedString>,
                false,
                move |_| proposals.update(|n| *n += 1),
            )))
        })
        .child(
            view()
                .w(px(100.0))
                .h(px(30.0))
                .rounded(px(4.0))
                .border(px(1.0))
                .border_color(palette.section_border)
                .bg(move || {
                    swatch
                        .get()
                        .map(|rgb| AdaptiveColor::rgb(rgb, rgb))
                        .unwrap_or(palette.surface)
                }),
        )
}

/// The gallery's second case: the preview text takes the chosen family.
fn font_sample(palette: Palette) -> impl IntoElement {
    let chosen = signal(Some(SharedString::from("Calibri")));
    view()
        .gap_3()
        .child(
            view().w(px(200.0)).child(fluent_combo_box(
                "Font",
                "Pick a font",
                options(
                    FONTS
                        .iter()
                        .map(|font| (font.to_string(), font.to_string())),
                ),
                computed(move || chosen.get()),
                false,
                move |value| chosen.set(Some(value)),
            )),
        )
        .child(
            text("The quick brown fox jumps over the lazy dog")
                .text_size(px(18.0))
                .text_color(palette.ink)
                .font_family(move || {
                    chosen
                        .get()
                        .map(|font| font.to_string())
                        .unwrap_or_else(|| "Segoe UI".to_owned())
                }),
        )
}

/// The gallery's third case: a closed list of sizes.
fn size_sample() -> impl IntoElement {
    let chosen = signal(Some(SharedString::from("11")));
    view().gap_3().child(
        view().w(px(200.0)).child(fluent_combo_box(
            "Font Size",
            "Pick a size",
            options(
                SIZES
                    .iter()
                    .map(|size| (size.to_string(), size.to_string())),
            ),
            computed(move || chosen.get()),
            false,
            move |value| chosen.set(Some(value)),
        )),
    )
}

#[component]
fn ComboBoxSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "ComboBox",
        FluentWindowOptions::default(),
        theme,
        || {
            let palette = FluentTheme::current().palette();
            specimen(
                view()
                    .gap(px(24.0))
                    // The Gallery page's own heading, and room for the list
                    // to centre the chosen row on its field: WinUI does the
                    // same, but a field too close to the window's top edge
                    // makes the overlay clamp its frame there.
                    .child(
                        view()
                            .flex_col()
                            .gap(px(8.0))
                            .child(text("ComboBox").text_size(px(28.0)).text_color(palette.ink))
                            .child(
                                text(
                                    "A control that lets a user choose a single \
                                     item from a list.",
                                )
                                .text_size(px(14.0))
                                .text_color(palette.muted),
                            ),
                    )
                    .child(color_sample(palette))
                    .child(font_sample(palette))
                    .child(size_sample()),
            )
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<ComboBoxSpecimen>(),
        FluentAppOptions {
            title: "ComboBox".to_owned(),
            app_id: "dev.fluent.nsh.showcase.combo-box".to_owned(),
            size: (720, 900),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
