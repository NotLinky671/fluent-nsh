//! WinUI Gallery TimePicker sample: the time field and its flyout picker.

use fluent_nsh::{
    controls::*,
    theme::FluentTheme,
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

fn example() -> impl IntoElement {
    let p = FluentTheme::current().palette();
    let args = std::env::args_os().collect::<Vec<_>>();
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let start_disabled = has("--disabled");
    let near_bottom = has("--near-bottom");
    let clock = if has("--24-hour") {
        ClockIdentifier::TwentyFourHour
    } else if has("--12-hour") {
        ClockIdentifier::TwelveHour
    } else {
        ClockIdentifier::System
    };
    let language = if has("--chinese") {
        CalendarLanguage::Chinese
    } else {
        CalendarLanguage::English
    };
    let minute_increment = if has("--minute-increment") { 15 } else { 1 };
    let initial = if has("--preset-odd") {
        Some(TimeOfDay::from_hms_opt(13, 47, 0).unwrap())
    } else if has("--preset") {
        Some(TimeOfDay::from_hms_opt(13, 45, 0).unwrap())
    } else {
        None
    };

    let time = signal(initial);
    let changes = signal(0_u32);
    let disabled = signal(if start_disabled {
        CheckboxState::Checked
    } else {
        CheckboxState::Unchecked
    });

    let settings = TimePickerSettings {
        header: Some(SharedString::from("Time")).into(),
        clock: clock.into(),
        minute_increment: minute_increment.into(),
        language: language.into(),
        disabled: computed(move || disabled.get() == CheckboxState::Checked).into(),
    };
    let picker = view()
        .w(px(300.))
        .child(fluent_time_picker(time, settings, move |next| {
            changes.update(|n| *n += 1);
            time.set(next);
        }));
    let fields = view()
        .flex_shrink_0()
        .gap(px(10.))
        .child(fluent_checkbox(
            "IsEnabled",
            computed(move || {
                if disabled.get() == CheckboxState::Checked {
                    CheckboxState::Unchecked
                } else {
                    CheckboxState::Checked
                }
            }),
            false,
            move |checked| {
                disabled.set(if checked == CheckboxState::Checked {
                    CheckboxState::Unchecked
                } else {
                    CheckboxState::Checked
                });
            },
        ))
        .child(
            text(move || match time.get() {
                Some(t) => format!("Selected: {}", t.format("%H:%M")),
                None => "Selected: none".to_owned(),
            })
            .text_size(px(14.))
            .text_color(p.ink),
        )
        .child(
            text(move || format!("Changes: {}", changes.get()))
                .text_size(px(14.))
                .text_color(p.ink),
        );

    specimen(
        view()
            .items_start()
            .gap(px(24.))
            .child(
                view()
                    .flex_col()
                    .gap(px(8.))
                    .child(text("TimePicker").text_size(px(28.)).text_color(p.ink))
                    .child(
                        text("A control that lets a user select a time.")
                            .text_size(px(14.))
                            .text_color(p.muted),
                    ),
            )
            .when(near_bottom, |v| v.child(view().h(px(260.))))
            .child(
                view()
                    .flex_row()
                    .items_start()
                    .gap(px(32.))
                    .child(picker)
                    .child(fields),
            ),
    )
}

#[component]
fn TimePickerSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "TimePicker",
        FluentWindowOptions::default(),
        specimen_theme(),
        example,
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<TimePickerSpecimen>(),
        FluentAppOptions {
            title: "TimePicker".to_owned(),
            app_id: "dev.fluent.nsh.showcase.time-picker".to_owned(),
            size: (720, 560),
            ..Default::default()
        },
    )
}
#[cfg(not(any(windows, target_os = "macos")))]
fn main() {}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::{
        ApproxTextEngine, Core, EventKind, EventPayload, MountItem, Points, Size, element::Root,
    };

    #[component]
    fn GallerySample() -> impl IntoElement {
        example()
    }

    #[test]
    fn gallery_sample_shows_header_placeholders_and_state() {
        let mut core = Core::new(
            ApproxTextEngine,
            Size {
                width: Points(720.),
                height: Points(560.),
            },
        );
        core.mount_root(&Root::new::<GallerySample>(|| ()));
        let batch = core.commit().unwrap();
        let texts: Vec<_> = batch
            .items
            .iter()
            .filter_map(|item| match item {
                MountItem::Text { text, .. } => Some(text.text.as_str()),
                _ => None,
            })
            .collect();
        assert!(texts.contains(&"Time"));
        assert!(texts.contains(&"hour"));
        assert!(texts.contains(&"minute"));
        assert!(texts.contains(&"Selected: none"));
        assert!(texts.contains(&"Changes: 0"));
        let trigger = batch.items.iter().find_map(|item| match item {
            MountItem::ViewProps { id, props } if props.accessibility.state.has_popup => Some(*id),
            _ => None,
        });
        let trigger = trigger.expect("picker trigger");
        assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
        let open = core.commit().unwrap();
        let has_accept = open.items.iter().any(|item| {
            matches!(item, MountItem::ViewProps { props, .. }
                if props.accessibility.label.as_deref() == Some("Accept"))
        });
        assert!(has_accept);
    }
}
