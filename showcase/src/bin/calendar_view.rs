//! WinUI Gallery CalendarView example, highlighting today without an initial selection.
use fluent_nsh::{
    controls::*,
    theme::FluentTheme,
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::specimen_theme;
use nsh_base::SelectItem;
use nsh_core::prelude::*;

fn choice(
    header: &'static str,
    labels: &[&'static str],
    current: Signal<SharedString>,
    change: impl Fn(SharedString) + 'static,
) -> impl IntoElement {
    let items: Vec<_> = labels
        .iter()
        .map(|&label| SelectItem::new(label, label))
        .collect();
    fluent_combo_box(
        header,
        "",
        items,
        computed(move || Some(current.get())),
        false,
        change,
    )
}
const LANGUAGES: &[(&str, CalendarLanguage)] = &[
    ("English", CalendarLanguage::English),
    ("简体中文", CalendarLanguage::Chinese),
    ("System", CalendarLanguage::System),
    ("繁體中文", CalendarLanguage::Tag("zh-TW")),
    ("日本語", CalendarLanguage::Tag("ja-JP")),
    ("한국어", CalendarLanguage::Tag("ko-KR")),
    ("Français", CalendarLanguage::Tag("fr-FR")),
    ("Deutsch", CalendarLanguage::Tag("de-DE")),
    ("Español", CalendarLanguage::Tag("es-ES")),
    ("Italiano", CalendarLanguage::Tag("it-IT")),
    ("Português", CalendarLanguage::Tag("pt-BR")),
    ("Русский", CalendarLanguage::Tag("ru-RU")),
    ("ไทย", CalendarLanguage::Tag("th-TH")),
    ("العربية", CalendarLanguage::Tag("ar-SA")),
    ("עברית", CalendarLanguage::Tag("he-IL")),
    ("فارسی", CalendarLanguage::Tag("fa-IR")),
    ("हिन्दी", CalendarLanguage::Tag("hi-IN")),
    ("Nederlands", CalendarLanguage::Tag("nl-NL")),
    ("Polski", CalendarLanguage::Tag("pl-PL")),
    ("Türkçe", CalendarLanguage::Tag("tr-TR")),
    ("English (UK)", CalendarLanguage::Tag("en-GB")),
];
const CALENDARS: &[(&str, CalendarIdentifier)] = &[
    ("GregorianCalendar", CalendarIdentifier::Gregorian),
    ("ThaiCalendar", CalendarIdentifier::Thai),
    ("HebrewCalendar", CalendarIdentifier::Hebrew),
    ("HijriCalendar", CalendarIdentifier::Hijri),
    ("PersianCalendar", CalendarIdentifier::Persian),
    ("UmAlQuraCalendar", CalendarIdentifier::UmAlQura),
];
fn lookup<T: Copy>(list: &[(&str, T)], value: &str) -> T {
    list.iter()
        .find(|entry| entry.0 == value)
        .unwrap_or(&list[0])
        .1
}
fn example() -> impl IntoElement {
    let p = FluentTheme::current().palette();
    let labels = signal(CheckboxState::Checked);
    let scope = signal(CheckboxState::Checked);
    let mode = signal(SharedString::from("Single"));
    let calendar = signal(SharedString::from("GregorianCalendar"));
    let language = signal(SharedString::from("English"));
    let settings = CalendarViewSettings {
        group_labels: computed(move || labels.get() == CheckboxState::Checked).into(),
        out_of_scope: computed(move || scope.get() == CheckboxState::Checked).into(),
        selection_mode: computed(move || match mode.get().as_ref() {
            "Multiple" => CalendarSelectionMode::Multiple,
            "None" => CalendarSelectionMode::None,
            _ => CalendarSelectionMode::Single,
        })
        .into(),
        identifier: computed(move || lookup(CALENDARS, &calendar.get())).into(),
        language: computed(move || lookup(LANGUAGES, &language.get())).into(),
        ..Default::default()
    };
    let selected = signal(Vec::<CalendarDate>::new());
    let controls = view()
        .w(px(240.))
        .flex_shrink_0()
        .p(px(16.))
        .border_l(px(1.))
        .border_color(p.border)
        .bg(p.surface)
        .gap(px(10.))
        .child(
            view()
                .child(fluent_checkbox(
                    "IsGroupLabelVisible",
                    labels,
                    false,
                    move |v| labels.set(v),
                ))
                .child(fluent_checkbox(
                    "IsOutOfScopeEnabled",
                    scope,
                    false,
                    move |v| scope.set(v),
                )),
        )
        .child(view().w(px(94.)).child(choice(
            "SelectionMode",
            &["None", "Single", "Multiple"],
            mode,
            move |v| {
                if v == "None" {
                    selected.set(vec![])
                } else if v == "Single" {
                    selected.update(|s| s.truncate(1))
                }
                mode.set(v);
            },
        )))
        .child(choice(
            "CalendarIdentifier",
            &CALENDARS.iter().map(|v| v.0).collect::<Vec<_>>(),
            calendar,
            move |v| calendar.set(v),
        ))
        .child(choice(
            "Language",
            &LANGUAGES.iter().map(|v| v.0).collect::<Vec<_>>(),
            language,
            move |v| language.set(v),
        ));
    view().size_full().bg(p.surface).p(px(10.)).child(
        scroll().size_full().child(
            view()
                .w_full()
                .min_h(px(360.))
                .flex_row()
                .rounded(px(8.))
                .border(px(1.))
                .border_color(p.border)
                .bg(p.canvas)
                .child(
                    view()
                        .flex_1()
                        .items_start()
                        .p(px(12.))
                        .child(fluent_calendar_view(selected, settings, move |v| {
                            selected.set(v)
                        })),
                )
                .child(controls),
        ),
    )
}
#[component]
fn CalendarViewSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "CalendarView",
        FluentWindowOptions::default(),
        specimen_theme(),
        example,
    )
}
#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<CalendarViewSpecimen>(),
        FluentAppOptions {
            title: "CalendarView".to_owned(),
            app_id: "dev.fluent.nsh.showcase.calendar-view".to_owned(),
            size: (1280, 420),
            ..Default::default()
        },
    )
}
#[cfg(not(any(windows, target_os = "macos")))]
fn main() {}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::{ApproxTextEngine, Core, MountItem, Points, Size, element::Root};

    #[component]
    fn CalendarExample() -> impl IntoElement {
        example()
    }

    #[test]
    fn opens_with_local_today_highlighted_but_unselected() {
        let mut core = Core::new(
            ApproxTextEngine,
            Size {
                width: Points(1280.),
                height: Points(420.),
            },
        );
        core.mount_root(&Root::new::<CalendarExample>(|| ()));
        let batch = core.commit().unwrap();
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let expected = CalendarViewSettings::default().today.to_string();
        let today = batch
            .items
            .iter()
            .find_map(|item| match item {
                MountItem::ViewProps { id, props }
                    if props.accessibility.label.as_deref() == Some(expected.as_str()) =>
                {
                    Some(*id)
                }
                _ => None,
            })
            .expect("local date is visible");
        assert!(batch.items.iter().any(|item| {
            matches!(item,MountItem::Frame{id,frame} if *id==today && frame.size.width.0==38. && frame.size.height.0==38.)
        }));
        assert!(batch.items.iter().any(|item| {
            matches!(item,MountItem::ViewStyle{id,style} if *id==today && style.border_radius.0==19. && style.borders.widths.top.0==0. && style.background_color.0 & 255 != 0)
        }));
        let selected: Vec<_> = batch
            .items
            .iter()
            .filter_map(|item| match item {
                MountItem::ViewProps { props, .. } if props.accessibility.state.selected => props
                    .accessibility
                    .label
                    .as_deref()
                    .filter(|label| label.parse::<CalendarDate>().is_ok()),
                _ => None,
            })
            .collect();
        assert!(
            selected.is_empty(),
            "unexpected initial selection: {selected:?}"
        );
    }
}
