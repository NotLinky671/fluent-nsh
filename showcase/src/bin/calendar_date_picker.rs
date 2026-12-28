//! WinUI Gallery CalendarDatePicker sample: the date field and its CalendarView flyout.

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

    let date = signal(None::<CalendarDate>);
    let changes = signal(0_u32);
    let disabled = signal(if start_disabled {
        CheckboxState::Checked
    } else {
        CheckboxState::Unchecked
    });
    let group_labels = signal(CheckboxState::Unchecked);
    let out_of_scope = signal(CheckboxState::Checked);

    let settings = CalendarDatePickerSettings {
        header: Some(SharedString::from("Calendar")).into(),
        placeholder: SharedString::from("Pick a date").into(),
        disabled: computed(move || disabled.get() == CheckboxState::Checked).into(),
        group_labels: computed(move || group_labels.get() == CheckboxState::Checked).into(),
        out_of_scope: computed(move || out_of_scope.get() == CheckboxState::Checked).into(),
        ..Default::default()
    };
    let picker =
        view()
            .w(px(300.))
            .child(fluent_calendar_date_picker(date, settings, move |next| {
                changes.update(|n| *n += 1);
                date.set(next);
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
        .child(fluent_checkbox(
            "IsGroupLabelVisible",
            group_labels,
            false,
            move |v| group_labels.set(v),
        ))
        .child(fluent_checkbox(
            "IsOutOfScopeEnabled",
            out_of_scope,
            false,
            move |v| out_of_scope.set(v),
        ))
        .child(
            text(move || match date.get() {
                Some(d) => format!("Selected: {d}"),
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
                    .child(
                        text("CalendarDatePicker")
                            .text_size(px(28.))
                            .text_color(p.ink),
                    )
                    .child(
                        text("A control that lets a user select a date.")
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
fn CalendarDatePickerSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "CalendarDatePicker",
        FluentWindowOptions::default(),
        specimen_theme(),
        example,
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<CalendarDatePickerSpecimen>(),
        FluentAppOptions {
            title: "CalendarDatePicker".to_owned(),
            app_id: "dev.fluent.nsh.showcase.calendar-date-picker".to_owned(),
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
    fn gallery_sample_shows_header_placeholder_and_state() {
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
        assert!(texts.contains(&"Calendar"));
        assert!(texts.contains(&"Pick a date"));
        assert!(texts.contains(&"Selected: none"));
        assert!(texts.contains(&"Changes: 0"));
        let trigger = batch.items.iter().find_map(|item| match item {
            MountItem::ViewProps { id, props } if props.accessibility.state.has_popup => Some(*id),
            _ => None,
        });
        let trigger = trigger.expect("picker trigger");
        assert!(core.component_event(trigger, EventKind::Press, &EventPayload::None));
        let open = core.commit().unwrap();
        assert!(open.items.iter().any(|item| {
            matches!(item, MountItem::Text { text, .. } if text.text.contains("202")
                && text.text.contains(' '))
        }));
    }
}
