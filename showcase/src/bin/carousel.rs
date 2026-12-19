//! The library owns the current page, its accessible group name and the counter.
//! There is no selection callback; the specimen does not mirror keys into a live region.

use fluent_nsh::{
    CarouselSlide, carousel,
    theme::FluentTheme,
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

#[component]
fn CarouselSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "Carousel",
        FluentWindowOptions::default(),
        specimen_theme(),
        move || {
            let theme = FluentTheme::current();
            let mut slides = vec![
                CarouselSlide::new("Design", "Build a clear visual hierarchy.", 0xe6f2fb),
                CarouselSlide::new("Develop", "Compose native controls and layouts.", 0xe8f5ec),
                CarouselSlide::new("Validate", "Check interaction and accessibility.", 0xf4ecfa),
            ];
            if let Some(count) =
                std::env::args().find_map(|arg| arg.strip_prefix("--slides=")?.parse().ok())
            {
                slides.truncate(count);
            }
            specimen(
                view().w_full().gap_3().child(carousel(slides)).child(
                    text(move || {
                        String::from(if theme.reduced_motion() {
                            "Reduced motion"
                        } else {
                            "Full motion"
                        })
                    })
                    .self_center()
                    .text_size(px(14.0))
                    .text_color(theme.palette().muted),
                ),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<CarouselSpecimen>(),
        FluentAppOptions {
            title: "Carousel".to_owned(),
            app_id: "dev.fluent.nsh.showcase.carousel".to_owned(),
            size: (900, 420),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
