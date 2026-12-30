//! The Border specimen: the WinUI Gallery `BorderPage.xaml` sample with its
//! live BorderThickness, Background and BorderBrush options.
//!
//! The Gallery case follows `BorderPage.xaml` (white background, 2 DIP gold
//! border, 18 DIP black text inset by 8 horizontally and 5 vertically) and its
//! options (Thickness 0..10 by 1, Background and BorderBrush Green/Yellow/Blue/
//! White). The geometry and motion cases are probe-only: they use solid,
//! distinct colours and a button-driven arena so the Windows probe can measure
//! layout and sample the transition without touching the pointer or window
//! state. `--geometry` and `--motion` select those cases; without a flag only
//! the Gallery section is shown.

use fluent_nsh::{
    controls::{
        BackgroundSizing, BorderSettings, BrushTransition, ButtonAppearance, SliderSettings,
        TextBlockSettings, fluent_border, fluent_border_empty, fluent_button, fluent_radio,
        fluent_radio_buttons, fluent_slider, fluent_text_block,
    },
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

/// WinUI Gallery `BorderPage.xaml` sample.
const GALLERY_TEXT: &str = "Text inside a border";
const GALLERY_GREEN: AdaptiveColor = AdaptiveColor::rgb(0x008000, 0x008000);
const GALLERY_YELLOW: AdaptiveColor = AdaptiveColor::rgb(0xFFFF00, 0xFFFF00);
const GALLERY_BLUE: AdaptiveColor = AdaptiveColor::rgb(0x0000FF, 0x0000FF);
const GALLERY_WHITE: AdaptiveColor = AdaptiveColor::rgb(0xFFFFFF, 0xFFFFFF);
/// `BorderPage.xaml.cs` uses `Colors.Gold` for the yellow border option and
/// darker shades for green and blue.
const GALLERY_GOLD: AdaptiveColor = AdaptiveColor::rgb(0xFFD700, 0xFFD700);
const GALLERY_DARK_GREEN: AdaptiveColor = AdaptiveColor::rgb(0x006400, 0x006400);
const GALLERY_DARK_BLUE: AdaptiveColor = AdaptiveColor::rgb(0x00008B, 0x00008B);

/// Static geometry colours, independent of the theme so the probe can find
/// each box, except for the translucent border which blends with what is
/// behind it.
const GEOMETRY_BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xC8102E, 0xC8102E);
const GEOMETRY_CHILD: AdaptiveColor = AdaptiveColor::rgb(0x107C10, 0x107C10);
const NO_CLIP_CHILD: AdaptiveColor = AdaptiveColor::rgb(0x7A1FA2, 0x7A1FA2);
const EMPTY_BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xF7630C, 0xF7630C);
const EMPTY_BORDER: AdaptiveColor = AdaptiveColor::rgb(0x0050C8, 0x0050C8);
const UNEQUAL_BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0x00B7C3, 0x00B7C3);
const UNEQUAL_BORDER: AdaptiveColor = AdaptiveColor::rgb(0xB4009E, 0xB4009E);
const UNEQUAL_CHILD: AdaptiveColor = AdaptiveColor::rgb(0xFFB900, 0xFFB900);

/// Motion colours: red -> blue -> green, all opaque and far apart in RGB.
const MOTION_RED: AdaptiveColor = AdaptiveColor::rgb(0xE81123, 0xE81123);
const MOTION_BLUE: AdaptiveColor = AdaptiveColor::rgb(0x0078D4, 0x0078D4);
const MOTION_GREEN: AdaptiveColor = AdaptiveColor::rgb(0x107C10, 0x107C10);

fn geometry_border() -> AdaptiveColor {
    // 50% alpha blue, so InnerBorderEdge blends with the page and
    // OuterBorderEdge blends with the background beneath the border.
    AdaptiveColor::from(rgba(0x0050_C880))
}

fn caption(palette: Palette, label: &'static str) -> impl IntoElement {
    text(label).text_size(px(12.0)).text_color(palette.muted)
}

fn page(palette: Palette, title: &'static str, description: &'static str) -> View {
    view().flex_col().gap(px(20.0)).items_start().child(
        view()
            .flex_col()
            .gap(px(4.0))
            .child(text(title).text_size(px(28.0)).text_color(palette.ink))
            .child(
                text(description)
                    .text_size(px(14.0))
                    .text_color(palette.muted),
            ),
    )
}

fn gallery_radio(
    label: &'static str,
    choice: Signal<usize>,
    index: usize,
) -> fluent_nsh::controls::RadioOption {
    fluent_radio(
        label,
        computed(move || choice.get() == index),
        false,
        move || choice.set(index),
    )
}

fn gallery_page(palette: Palette) -> View {
    let thickness = signal(2.0_f64);
    let background_choice = signal(3_usize);
    let border_choice = signal(1_usize);
    let background = computed(move || match background_choice.get() {
        0 => GALLERY_GREEN,
        1 => GALLERY_YELLOW,
        2 => GALLERY_BLUE,
        _ => GALLERY_WHITE,
    });
    let border_brush = computed(move || match border_choice.get() {
        0 => GALLERY_DARK_GREEN,
        1 => GALLERY_GOLD,
        2 => GALLERY_DARK_BLUE,
        _ => GALLERY_WHITE,
    });
    let border = fluent_border(
        BorderSettings::new()
            .background(background)
            .border_brush(border_brush)
            .border_thickness_all(computed(move || thickness.get() as f32))
            .padding(Edges::from([5.0_f32, 8.0, 5.0, 8.0])),
        fluent_text_block(
            GALLERY_TEXT,
            TextBlockSettings::new()
                .font_size(18.0)
                .foreground(AdaptiveColor::rgb(0x000000, 0x000000)),
        ),
    );
    let settings = view()
        .flex_col()
        .items_start()
        .gap(px(12.0))
        .child(view().w(px(360.0)).child(fluent_slider(
            "BorderThickness",
            thickness,
            SliderSettings::new().range(0.0, 10.0).step(1.0),
            move |next| thickness.set(next),
        )))
        .child(
            view()
                .flex_row()
                .items_start()
                .gap(px(8.0))
                .child(view().w(px(176.0)).child(fluent_radio_buttons(
                    "Background",
                    [
                        gallery_radio("Green", background_choice, 0),
                        gallery_radio("Yellow", background_choice, 1),
                        gallery_radio("Blue", background_choice, 2),
                        gallery_radio("White", background_choice, 3),
                    ],
                )))
                .child(view().w(px(176.0)).child(fluent_radio_buttons(
                    "BorderBrush",
                    [
                        gallery_radio("Green", border_choice, 0),
                        gallery_radio("Yellow", border_choice, 1),
                        gallery_radio("Blue", border_choice, 2),
                        gallery_radio("White", border_choice, 3),
                    ],
                ))),
        );
    page(
        palette,
        "Border",
        "A container with a background, border, rounded corners and padding around one child.",
    )
    .child(
        view()
            .flex_col()
            .gap(px(12.0))
            .items_start()
            .child(caption(
                palette,
                "Gallery sample with live BorderThickness, Background and BorderBrush options",
            ))
            .child(border)
            .child(settings),
    )
}

fn sizing_case(sizing: BackgroundSizing) -> impl IntoElement {
    fluent_border(
        BorderSettings::new()
            .background(GEOMETRY_BACKGROUND)
            .background_sizing(sizing)
            .border_brush(geometry_border())
            .border_thickness_all(8.0)
            .corner_radius_all(20.0)
            .padding_all(10.0),
        view().size_full().bg(GEOMETRY_CHILD),
    )
    .w(px(260.0))
    .h(px(140.0))
}

fn geometry_page(palette: Palette) -> View {
    let empty = fluent_border_empty(
        BorderSettings::new()
            .background(EMPTY_BACKGROUND)
            .border_brush(EMPTY_BORDER)
            .border_thickness_all(6.0)
            .padding_all(10.0),
    )
    .flex_none();
    let unequal = fluent_border(
        BorderSettings::new()
            .background(UNEQUAL_BACKGROUND)
            .border_brush(UNEQUAL_BORDER)
            .border_thickness(Edges::from([4.0_f32, 12.0, 8.0, 20.0]))
            .padding(Edges::from([6.0_f32, 10.0, 14.0, 18.0])),
        view().size_full().bg(UNEQUAL_CHILD),
    )
    .w(px(260.0))
    .h(px(140.0));
    let no_clip = fluent_border(
        BorderSettings::new().corner_radius_all(32.0),
        view().size_full().bg(NO_CLIP_CHILD),
    )
    .w(px(140.0))
    .h(px(140.0));

    page(
        palette,
        "Border geometry",
        "Background sizing, child placement, empty measurement and per-edge border/padding.",
    )
    .child(
        view()
            .flex_col()
            .gap(px(6.0))
            .items_start()
            .child(caption(
                palette,
                "InnerBorderEdge (left) and OuterBorderEdge (right): translucent 8 DIP border",
            ))
            .child(
                view()
                    .flex_row()
                    .items_start()
                    .gap(px(24.0))
                    .child(sizing_case(BackgroundSizing::InnerBorderEdge))
                    .child(sizing_case(BackgroundSizing::OuterBorderEdge)),
            ),
    )
    .child(
        view()
            .flex_col()
            .gap(px(6.0))
            .items_start()
            .child(caption(
                palette,
                "No child clipping (left, 32 DIP corners) and empty border (right, border + padding)",
            ))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(24.0))
                    .child(no_clip)
                    .child(empty),
            ),
    )
    .child(
        view()
            .flex_col()
            .gap(px(6.0))
            .items_start()
            .child(caption(
                palette,
                "Unequal border [4,12,8,20] and padding [6,10,14,18], top-left to left",
            ))
            .child(unequal),
    )
}

fn motion_action(
    label: &'static str,
    background: Signal<AdaptiveColor>,
    changes: Signal<u32>,
    color: AdaptiveColor,
) -> impl IntoElement {
    fluent_button(label, ButtonAppearance::Default, false, move || {
        background.set(color);
        changes.update(|count| *count += 1);
    })
}

fn motion_page(palette: Palette) -> View {
    let background = signal(MOTION_RED);
    let transition_enabled = signal(true);
    let duration_ms = signal(150.0_f32);
    let changes = signal(0_u32);
    let transition = computed(move || {
        transition_enabled
            .get()
            .then(|| BrushTransition::new().duration(duration_ms))
    });
    let arena = fluent_border_empty(
        BorderSettings::new()
            .background(background)
            .corner_radius_all(8.0)
            .background_transition(transition),
    )
    .w(px(360.0))
    .h(px(200.0));

    page(
        palette,
        "Border background transition",
        "Only Background animates; 150 ms linear by default, with a transparent target applying immediately.",
    )
    .child(arena)
    .child(
        view()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(motion_action(
                "Set background to blue",
                background,
                changes,
                MOTION_BLUE,
            ))
            .child(motion_action(
                "Set background to red",
                background,
                changes,
                MOTION_RED,
            ))
            .child(motion_action(
                "Set background to green",
                background,
                changes,
                MOTION_GREEN,
            ))
            .child(fluent_button(
                "Clear background",
                ButtonAppearance::Default,
                false,
                move || {
                    background.set(AdaptiveColor::TRANSPARENT);
                    changes.update(|count| *count += 1);
                },
            )),
    )
    .child(
        view()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(fluent_button(
                "Disable background transition",
                ButtonAppearance::Default,
                false,
                move || transition_enabled.set(false),
            ))
            .child(fluent_button(
                "Enable background transition",
                ButtonAppearance::Default,
                false,
                move || transition_enabled.set(true),
            ))
            .child(fluent_button(
                "Background duration 150 ms",
                ButtonAppearance::Default,
                false,
                move || duration_ms.set(150.0),
            ))
            .child(fluent_button(
                "Background duration 600 ms",
                ButtonAppearance::Default,
                false,
                move || duration_ms.set(600.0),
            )),
    )
    .child(
        view()
            .flex_col()
            .gap(px(4.0))
            .child(
                text(move || SharedString::from(format!("Background changes: {}", changes.get())))
                    .text_size(px(14.0))
                    .text_color(palette.ink),
            )
            .child(
                text(move || {
                    SharedString::from(format!(
                        "BackgroundTransition: {}, {:.0} ms",
                        if transition_enabled.get() {
                            "enabled"
                        } else {
                            "disabled"
                        },
                        duration_ms.get()
                    ))
                })
                .text_size(px(14.0))
                .text_color(palette.muted),
            ),
    )
}

fn has_flag(flag: &str) -> bool {
    std::env::args_os().any(|argument| argument == flag)
}

#[component]
fn BorderSpecimen() -> impl IntoElement {
    let theme = specimen_theme();
    fluent_window(
        "main",
        "Border",
        FluentWindowOptions::default(),
        theme,
        || {
            let palette = FluentTheme::current().palette();
            let content = if has_flag("--geometry") {
                geometry_page(palette).into_element()
            } else if has_flag("--motion") {
                motion_page(palette).into_element()
            } else {
                gallery_page(palette).into_element()
            };
            specimen(content)
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<BorderSpecimen>(),
        FluentAppOptions {
            title: "Border".to_owned(),
            app_id: "dev.fluent.nsh.showcase.border".to_owned(),
            size: (1040, 860),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
