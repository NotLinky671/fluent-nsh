//! Standalone Flyout specimen: an "Empty cart" confirmation flyout with live
//! request, background and cart readouts.
//!
//! Flags: `--placement=<mode>`, `--near-top` (place the trigger at the top of
//! the window so the default Top placement flips), `--no-animations`, plus the
//! shared specimen theme flags.

use fluent_nsh::{
    controls::{
        ButtonAppearance, FlyoutPlacementMode, FlyoutSettings, fluent_button,
        fluent_flyout_with_open,
    },
    theme::FluentTheme,
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

fn has_flag(flag: &str) -> bool {
    std::env::args_os().any(|arg| arg == flag)
}

fn placement_flag() -> FlyoutPlacementMode {
    let value = std::env::args_os().find_map(|arg| {
        arg.to_str()
            .and_then(|arg| arg.strip_prefix("--placement="))
            .map(str::to_owned)
    });
    match value.as_deref() {
        Some("bottom") => FlyoutPlacementMode::Bottom,
        Some("left") => FlyoutPlacementMode::Left,
        Some("right") => FlyoutPlacementMode::Right,
        Some("full") => FlyoutPlacementMode::Full,
        Some("top-left") => FlyoutPlacementMode::TopEdgeAlignedLeft,
        Some("top-right") => FlyoutPlacementMode::TopEdgeAlignedRight,
        Some("bottom-left") => FlyoutPlacementMode::BottomEdgeAlignedLeft,
        Some("bottom-right") => FlyoutPlacementMode::BottomEdgeAlignedRight,
        Some("left-top") => FlyoutPlacementMode::LeftEdgeAlignedTop,
        Some("left-bottom") => FlyoutPlacementMode::LeftEdgeAlignedBottom,
        Some("right-top") => FlyoutPlacementMode::RightEdgeAlignedTop,
        Some("right-bottom") => FlyoutPlacementMode::RightEdgeAlignedBottom,
        _ => FlyoutPlacementMode::Top,
    }
}

#[component]
fn FlyoutSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "Flyout",
        FluentWindowOptions::default(),
        specimen_theme(),
        || {
            let theme = FluentTheme::current();
            let palette = theme.palette();
            let placement = placement_flag();
            let animations = !has_flag("--no-animations");
            let near_top = has_flag("--near-top");
            let near_right = has_flag("--near-right");
            let cart = signal(3_u32);
            let requests = signal(0_u32);
            let background = signal(0_u32);
            let confirm = element_ref();

            let title = view()
                .flex_col()
                .gap(px(4.0))
                .child(
                    text("Flyout")
                        .text_size(px(22.0))
                        .line_height(px(28.0))
                        .text_color(palette.ink),
                )
                .child(
                    text("A light-dismiss flyout with arbitrary content, anchored above its trigger.")
                        .text_color(palette.muted),
                );

            let sample = view()
                .flex_col()
                .items_start()
                .gap(px(12.0))
                .child(fluent_flyout_with_open(
                    fluent_button("Empty cart", ButtonAppearance::Default, false, || {}),
                    move |handle| {
                        handle.focus_on_open(&confirm);
                        view()
                            .flex_col()
                            .gap(px(12.0))
                            .child(
                                text("All items will be removed. Do you want to continue?")
                                    .text_color(palette.ink),
                            )
                            .child(
                                fluent_button(
                                    "Yes, empty my cart",
                                    ButtonAppearance::Default,
                                    false,
                                    move || {
                                        cart.set(0);
                                        handle.close();
                                    },
                                )
                                .element_ref(&confirm),
                            )
                    },
                    FlyoutSettings::default()
                        .placement(placement)
                        .animations_enabled(animations),
                    None,
                    false,
                    move |open| {
                        let _ = open;
                        requests.update(|n| *n += 1);
                    },
                ))
                .child(text(move || format!("Cart: {} items", cart.get())).text_color(palette.ink))
                .child(
                    text(move || format!("Requests: {}", requests.get())).text_color(palette.ink),
                )
                .child(
                    text(move || format!("Background: {}", background.get()))
                        .text_color(palette.ink),
                )
                .child(
                    text(move || {
                        format!(
                            "Motion: {}",
                            if theme.reduced_motion() || !animations {
                                "Instant"
                            } else {
                                "PopupThemeTransition"
                            }
                        )
                    })
                    .text_color(palette.muted),
                )
                .child(fluent_button(
                    "Background action",
                    ButtonAppearance::Default,
                    false,
                    move || background.update(|n| *n += 1),
                ));

            let sample = if near_right {
                view().w_full().flex_col().items_end().child(sample)
            } else if placement == FlyoutPlacementMode::Full {
                // Keep the trigger and background button clear of the centred
                // full-width presenter so the backdrop can be tested over them.
                view().w_full().flex_col().items_start().child(sample)
            } else {
                view().w_full().flex_col().items_center().child(sample)
            };
            let cases = if near_top {
                view()
                    .w_full()
                    .flex_col()
                    .items_start()
                    .gap(px(24.0))
                    .child(sample)
                    .child(title)
            } else {
                view()
                    .w_full()
                    .flex_col()
                    .items_start()
                    .gap(px(32.0))
                    .child(title)
                    .child(sample)
            };
            view().size_full().child(specimen(cases))
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<FlyoutSpecimen>(),
        FluentAppOptions {
            title: "Flyout".to_owned(),
            app_id: "dev.fluent.nsh.showcase.flyout".to_owned(),
            size: (900, 560),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
