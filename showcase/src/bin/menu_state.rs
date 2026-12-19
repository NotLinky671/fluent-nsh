//! One menu trigger per run. The trace distinguishes callback order from final UI state.
use fluent_nsh::{
    controls::{
        ButtonAppearance, fluent_button, fluent_drop_down_button, fluent_menu_item,
        fluent_split_button, fluent_toggle_split_button,
    },
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

#[component]
fn MenuStateSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "Menu requests",
        FluentWindowOptions::default(),
        specimen_theme(),
        || {
            let trace = signal(String::new());
            let record = move |event: &str| trace.update(|log| log.push_str(event));
            let change = move |next| record(if next { " open" } else { " close" });
            let primary = move || record(" press");
            let mut items = view().flex_col();
            for label in ["First", "Second", "Third", "Last"] {
                items = items.child(fluent_menu_item(label, false, move || record(" pick")));
            }
            let has = |flag: &str| std::env::args_os().any(|arg| arg == flag);
            let trigger = if has("--toggle") {
                let checked = signal(false);
                fluent_toggle_split_button(
                    "Actions",
                    checked,
                    false,
                    None,
                    false,
                    change,
                    move |next| {
                        record(if next { " on" } else { " off" });
                        checked.set(next);
                    },
                    primary,
                    items,
                )
                .into_element()
            } else if has("--split") {
                fluent_split_button("Actions", false, None, false, change, primary, items)
                    .into_element()
            } else {
                fluent_drop_down_button("Actions", false, None, false, change, items).into_element()
            };
            let background = move |label: &'static str| {
                fluent_button(label, ButtonAppearance::Default, false, move || {
                    record(" background")
                })
            };
            specimen(
                view()
                    .items_start()
                    .gap(px(4.0))
                    // Wrapping the event log must not move an already measured anchor.
                    .child(
                        view()
                            .h(px(48.0))
                            .child(text(move || format!("Events:{}", trace.get()))),
                    )
                    .child(view().h(px(136.0)))
                    .child(
                        view()
                            .flex_row()
                            .gap(px(120.0))
                            .child(trigger)
                            .child(background("Outside")),
                    )
                    .child(background("Behind")),
            )
            .into_element()
        },
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<MenuStateSpecimen>(),
        FluentAppOptions {
            title: "Menu requests".to_owned(),
            app_id: "dev.fluent.nsh.showcase.menu-state".to_owned(),
            size: (680, 440),
            ..Default::default()
        },
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("This specimen runs on the Native Shell Windows and macOS backends.");
}
