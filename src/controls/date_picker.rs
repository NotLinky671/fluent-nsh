//! WinUI's `DatePicker`: a three-column date field (day, month, year) that
//! opens the looping-selector flyout centred over the field.
//!
//! The field, flyout presenter, accept/dismiss row and looping selectors are
//! shared with TimePicker through [`super::picker`]. The flyout uses WinUI's
//! `PickerFlyoutThemeTransition`: a 250 ms vertical clip expansion around the
//! field centre on open, and a 167 ms clip contraction with a linear fade over
//! the last 83 ms on close.

use std::rc::Rc;

use chrono::{Datelike, Local};
use nsh_core::{
    element::{after_render, element_ref, overlay, watch_measure},
    prelude::*,
};

use super::calendar_view::{CalendarDate, CalendarIdentifier, CalendarLanguage};
use super::menu_state::menu_state;
use super::picker::{
    FLYOUT_MARGIN, FLYOUT_TOP_OFFSET, PickerFrame, PickerMotion, looping_selector, picker_field,
    picker_presenter,
};
use crate::globalization::{Calendar as Locale, DateField};
use crate::theme::FluentTheme;

const FIELD_MIN_WIDTH: f32 = 296.0;
const FIELD_MAX_WIDTH: f32 = 456.0;

#[cfg(test)]
mod tests;

/// `DatePicker`'s properties beyond the selected date and its change callback.
///
/// The date anchors (`today`) are read once on construction; formats,
/// visibility, locale, bounds and disabled state follow their [`Prop`]s.
#[derive(Clone, Copy)]
pub struct DatePickerSettings {
    /// `Header`: the label above the field. `None` hides it.
    pub header: Prop<Option<SharedString>>,
    /// `DayVisible`.
    pub day_visible: Prop<bool>,
    /// `MonthVisible`.
    pub month_visible: Prop<bool>,
    /// `YearVisible`.
    pub year_visible: Prop<bool>,
    /// `DayFormat`: default `"day"` (the day number).
    pub day_format: Prop<SharedString>,
    /// `MonthFormat`: default `"{month.full}"`.
    pub month_format: Prop<SharedString>,
    /// `YearFormat`: default `"{year.full}"`.
    pub year_format: Prop<SharedString>,
    /// The locale used for formatting, column order and the calendar.
    pub language: Prop<CalendarLanguage>,
    /// `CalendarIdentifier`: the calendar the flyout displays. Public dates
    /// stay Gregorian.
    pub identifier: Prop<CalendarIdentifier>,
    /// The date anchored as today for the default ±100 year range and the
    /// flyout preview when no date is selected.
    pub today: CalendarDate,
    /// `MinYear`. `None` uses `today` minus 100 Gregorian years.
    pub min_year: Prop<Option<CalendarDate>>,
    /// `MaxYear`. `None` uses `today` plus 100 Gregorian years.
    pub max_year: Prop<Option<CalendarDate>>,
    /// `IsEnabled`.
    pub disabled: Prop<bool>,
}

impl Default for DatePickerSettings {
    fn default() -> Self {
        Self {
            header: Prop::from(None),
            day_visible: Prop::from(true),
            month_visible: Prop::from(true),
            year_visible: Prop::from(true),
            day_format: Prop::from(SharedString::from("day")),
            month_format: Prop::from(SharedString::from("{month.full}")),
            year_format: Prop::from(SharedString::from("{year.full}")),
            language: Prop::from(CalendarLanguage::English),
            identifier: Prop::from(CalendarIdentifier::Gregorian),
            today: Local::now().date_naive(),
            min_year: Prop::from(None),
            max_year: Prop::from(None),
            disabled: Prop::from(false),
        }
    }
}

impl DatePickerSettings {
    /// WinUI's defaults: no header, all three fields visible, day number,
    /// full month and full year, English/Gregorian, ±100 years around today,
    /// enabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Header`.
    pub fn header(mut self, header: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.header = header.into();
        self
    }

    /// `DayVisible`.
    pub fn day_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.day_visible = visible.into();
        self
    }

    /// `MonthVisible`.
    pub fn month_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.month_visible = visible.into();
        self
    }

    /// `YearVisible`.
    pub fn year_visible(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.year_visible = visible.into();
        self
    }

    /// `DayFormat`.
    pub fn day_format(mut self, format: impl Into<Prop<SharedString>>) -> Self {
        self.day_format = format.into();
        self
    }

    /// `MonthFormat`.
    pub fn month_format(mut self, format: impl Into<Prop<SharedString>>) -> Self {
        self.month_format = format.into();
        self
    }

    /// `YearFormat`.
    pub fn year_format(mut self, format: impl Into<Prop<SharedString>>) -> Self {
        self.year_format = format.into();
        self
    }

    /// The locale used for formatting, column order and the calendar.
    pub fn language(mut self, language: impl Into<Prop<CalendarLanguage>>) -> Self {
        self.language = language.into();
        self
    }

    /// `CalendarIdentifier`.
    pub fn identifier(mut self, identifier: impl Into<Prop<CalendarIdentifier>>) -> Self {
        self.identifier = identifier.into();
        self
    }

    /// The date anchored as today.
    pub fn today(mut self, today: CalendarDate) -> Self {
        self.today = today;
        self
    }

    /// `MinYear`.
    pub fn min_year(mut self, min: impl Into<Prop<Option<CalendarDate>>>) -> Self {
        self.min_year = min.into();
        self
    }

    /// `MaxYear`.
    pub fn max_year(mut self, max: impl Into<Prop<Option<CalendarDate>>>) -> Self {
        self.max_year = max.into();
        self
    }

    /// `MinYear` and `MaxYear` together.
    pub fn year_range(
        self,
        min: impl Into<Prop<Option<CalendarDate>>>,
        max: impl Into<Prop<Option<CalendarDate>>>,
    ) -> Self {
        self.min_year(min).max_year(max)
    }

    /// `IsEnabled`.
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

fn first_date() -> CalendarDate {
    CalendarDate::from_ymd_opt(1, 1, 1).expect("first representable date")
}

fn last_date() -> CalendarDate {
    CalendarDate::from_ymd_opt(9999, 12, 31).expect("last representable date")
}

fn bounded(d: CalendarDate) -> CalendarDate {
    d.clamp(first_date(), last_date())
}

fn add_years_clamped(d: CalendarDate, delta: i32) -> CalendarDate {
    let year = (d.year() + delta).clamp(1, 9999);
    let mut day = d.day();
    loop {
        if let Some(date) = CalendarDate::from_ymd_opt(year, d.month(), day) {
            return date;
        }
        if day <= 1 {
            break;
        }
        day -= 1;
    }
    CalendarDate::from_ymd_opt(year, d.month(), 1).unwrap_or_else(first_date)
}

fn year_end(locale: &Locale, d: CalendarDate) -> CalendarDate {
    let start = locale.year_start(d);
    locale
        .shift_years(start, 1)
        .pred_opt()
        .unwrap_or_else(last_date)
        .max(start)
}

fn month_end(locale: &Locale, d: CalendarDate) -> CalendarDate {
    let start = locale.month_start(d);
    locale
        .shift_months(start, 1)
        .pred_opt()
        .unwrap_or(start)
        .max(start)
}

fn month_starts_in_year(locale: &Locale, d: CalendarDate) -> Vec<CalendarDate> {
    let start = locale.year_start(d);
    let end = year_end(locale, start);
    let mut out = Vec::new();
    let mut current = start;
    while current <= end && out.len() < 14 {
        out.push(current);
        let next = locale.shift_months(current, 1);
        if next <= current || next > end {
            break;
        }
        current = next;
    }
    out
}

fn days_in_month(locale: &Locale, d: CalendarDate) -> Vec<CalendarDate> {
    let start = locale.month_start(d);
    let end = month_end(locale, d);
    let mut out = Vec::new();
    let mut current = start;
    while current <= end {
        out.push(current);
        let Some(next) = current.succ_opt() else {
            break;
        };
        current = next;
    }
    out
}

fn year_starts(locale: &Locale, start: CalendarDate, end: CalendarDate) -> Vec<CalendarDate> {
    let mut out = Vec::new();
    let mut current = start;
    while current <= end && out.len() < 10_000 {
        out.push(current);
        let next = locale.shift_years(current, 1);
        if next <= current {
            break;
        }
        current = next;
    }
    out
}

fn is_chinese(language: CalendarLanguage) -> bool {
    match language {
        CalendarLanguage::Chinese => true,
        CalendarLanguage::Tag(tag) => tag.starts_with("zh"),
        _ => false,
    }
}

fn placeholder_for(language: CalendarLanguage, field: DateField) -> SharedString {
    let zh = is_chinese(language);
    SharedString::from(match (field, zh) {
        (DateField::Day, false) => "day",
        (DateField::Month, false) => "month",
        (DateField::Year, false) => "year",
        (DateField::Day, true) => "日",
        (DateField::Month, true) => "月",
        (DateField::Year, true) => "年",
    })
}

fn column_label(language: CalendarLanguage, field: DateField) -> SharedString {
    let zh = is_chinese(language);
    SharedString::from(match (field, zh) {
        (DateField::Day, false) => "Day",
        (DateField::Month, false) => "Month",
        (DateField::Year, false) => "Year",
        (DateField::Day, true) => "日",
        (DateField::Month, true) => "月",
        (DateField::Year, true) => "年",
    })
}

fn column_weight(field: DateField) -> f32 {
    match field {
        DateField::Month => 132.0,
        DateField::Day | DateField::Year => 78.0,
    }
}

fn field_ref(
    field: DateField,
    day_ref: ElementRef,
    month_ref: ElementRef,
    year_ref: ElementRef,
) -> ElementRef {
    match field {
        DateField::Day => day_ref,
        DateField::Month => month_ref,
        DateField::Year => year_ref,
    }
}

#[derive(Clone)]
struct DisplayCalendar(Rc<Locale>);
impl PartialEq for DisplayCalendar {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Copy, PartialEq)]
struct DateRange {
    valid: bool,
    start: CalendarDate,
    end: CalendarDate,
}

/// WinUI's `DatePicker`: a day/month/year field that opens a looping-selector
/// flyout centred over it.
///
/// `date` is the committed date; the flyout edits a preview that is committed
/// only by Accept (or Enter/Space/Alt+Up/Alt+Down in a column). Dismiss,
/// Escape and outside presses discard the preview. With no selected date the
/// field shows the localized day/month/year placeholders and the flyout starts
/// at today (clamped to the year range). Accepting commits the preview and
/// closes; the caller owns the value.
pub fn fluent_date_picker(
    date: impl Into<Prop<Option<CalendarDate>>>,
    settings: DatePickerSettings,
    change: impl Fn(Option<CalendarDate>) + 'static,
) -> impl IntoElement {
    fluent_date_picker_with_open(date, settings, None, false, |_| {}, change)
}

/// [`fluent_date_picker`] with controlled or initially open flyout state,
/// like a menu button.
pub fn fluent_date_picker_with_open(
    date: impl Into<Prop<Option<CalendarDate>>>,
    settings: DatePickerSettings,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    change: impl Fn(Option<CalendarDate>) + 'static,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let p = theme.palette();
    let date: Prop<Option<CalendarDate>> = date.into();
    let notify: Rc<dyn Fn(Option<CalendarDate>)> = Rc::new(change);
    let (is_open, change_open) = menu_state(
        open.into(),
        default_open,
        settings.disabled,
        Rc::new(on_open_change),
    );

    let locale = computed(move || {
        DisplayCalendar(Rc::new(Locale::new(
            settings.language.get(),
            settings.identifier.get(),
        )))
    });
    let range = computed(move || {
        let loc = locale.get();
        let loc = &loc.0;
        let today = bounded(settings.today);
        let min = settings
            .min_year
            .get()
            .unwrap_or_else(|| add_years_clamped(today, -100));
        let max = settings
            .max_year
            .get()
            .unwrap_or_else(|| add_years_clamped(today, 100));
        let min = bounded(min);
        let max = bounded(max);
        if min > max {
            return DateRange {
                valid: false,
                start: min,
                end: max,
            };
        }
        let start = loc.year_start(min);
        let end = year_end(loc, max);
        DateRange {
            valid: start <= end,
            start,
            end,
        }
    });
    let selected_date = computed(move || {
        let r = range.get();
        date.get().map(|d| {
            let d = bounded(d);
            if r.valid { d.clamp(r.start, r.end) } else { d }
        })
    });
    {
        let notify = Rc::clone(&notify);
        effect(move || {
            let r = range.get();
            if !r.valid {
                return;
            }
            if let Some(d) = date.get() {
                let clamped = bounded(d).clamp(r.start, r.end);
                if clamped != d {
                    notify(Some(clamped));
                }
            }
        });
    }
    let visible = computed(move || {
        let loc = locale.get();
        let order = loc.0.date_order();
        let mut fields: Vec<DateField> = order
            .fields
            .into_iter()
            .filter(|field| match field {
                DateField::Day => settings.day_visible.get(),
                DateField::Month => settings.month_visible.get(),
                DateField::Year => settings.year_visible.get(),
            })
            .collect();
        if order.rtl {
            fields.reverse();
        }
        fields
    });

    let year_dates = computed(move || {
        let r = range.get();
        if !r.valid {
            return Vec::new();
        }
        let loc = locale.get();
        year_starts(&loc.0, r.start, r.end)
    });
    let year_items: Prop<Vec<SharedString>> = computed(move || {
        let loc = locale.get();
        let format = settings.year_format.get();
        year_dates
            .get()
            .iter()
            .map(|d| SharedString::from(loc.0.format(*d, Some(format.as_str()))))
            .collect()
    })
    .into();

    let preview = signal(Option::<CalendarDate>::None);
    let effective_preview = computed(move || {
        let r = range.get();
        if !r.valid {
            return None;
        }
        let base = preview
            .get()
            .or_else(|| selected_date.get())
            .unwrap_or_else(|| bounded(settings.today));
        Some(bounded(base).clamp(r.start, r.end))
    });

    let month_dates = computed(move || {
        let Some(preview) = effective_preview.get() else {
            return Vec::new();
        };
        let loc = locale.get();
        month_starts_in_year(&loc.0, preview)
    });
    let month_items: Prop<Vec<SharedString>> = computed(move || {
        let loc = locale.get();
        let format = settings.month_format.get();
        month_dates
            .get()
            .iter()
            .map(|d| SharedString::from(loc.0.format(*d, Some(format.as_str()))))
            .collect()
    })
    .into();

    let day_dates = computed(move || {
        let Some(preview) = effective_preview.get() else {
            return Vec::new();
        };
        let loc = locale.get();
        days_in_month(&loc.0, preview)
    });
    let day_items: Prop<Vec<SharedString>> = computed(move || {
        let loc = locale.get();
        let format = settings.day_format.get();
        day_dates
            .get()
            .iter()
            .map(|d| SharedString::from(loc.0.format(*d, Some(format.as_str()))))
            .collect()
    })
    .into();

    let year_index = computed(move || {
        let Some(preview) = effective_preview.get() else {
            return 0;
        };
        let loc = locale.get();
        let start = loc.0.year_start(preview);
        year_dates
            .get()
            .iter()
            .position(|d| *d == start)
            .unwrap_or(0)
    });
    let month_index = computed(move || {
        let Some(preview) = effective_preview.get() else {
            return 0;
        };
        let loc = locale.get();
        let start = loc.0.month_start(preview);
        month_dates
            .get()
            .iter()
            .position(|d| *d == start)
            .unwrap_or(0)
    });
    let day_index = computed(move || {
        let Some(preview) = effective_preview.get() else {
            return 0;
        };
        day_dates
            .get()
            .iter()
            .position(|d| *d == preview)
            .unwrap_or(0)
    });
    let year_selected: Prop<usize> = year_index.into();
    let month_selected: Prop<usize> = month_index.into();
    let day_selected: Prop<usize> = day_index.into();

    let on_year: Rc<dyn Fn(usize)> = {
        Rc::new(move |index: usize| {
            let r = range.get_untracked();
            if !r.valid {
                return;
            }
            let Some(&target) = year_dates.get_untracked().get(index) else {
                return;
            };
            let loc = locale.get_untracked();
            let base = effective_preview.get_untracked().unwrap_or(target);
            let old = year_index.get_untracked();
            let delta = index as i32 - old as i32;
            let next = loc.0.shift_years(base, delta).clamp(r.start, r.end);
            preview.set(Some(next));
        })
    };
    let on_month: Rc<dyn Fn(usize)> = {
        Rc::new(move |index: usize| {
            let r = range.get_untracked();
            if !r.valid {
                return;
            }
            let Some(&target) = month_dates.get_untracked().get(index) else {
                return;
            };
            let loc = locale.get_untracked();
            let base = effective_preview.get_untracked().unwrap_or(target);
            let old = month_index.get_untracked();
            let delta = index as i32 - old as i32;
            let next = loc.0.shift_months(base, delta).clamp(r.start, r.end);
            preview.set(Some(next));
        })
    };
    let on_day: Rc<dyn Fn(usize)> = {
        Rc::new(move |index: usize| {
            let r = range.get_untracked();
            if !r.valid {
                return;
            }
            let Some(&target) = day_dates.get_untracked().get(index) else {
                return;
            };
            preview.set(Some(target.clamp(r.start, r.end)));
        })
    };

    let dismiss = move || {
        preview.set(None);
        change_open(false);
    };
    let on_dismiss: Rc<dyn Fn()> = Rc::new(dismiss);
    let on_accept: Rc<dyn Fn()> = {
        let notify = Rc::clone(&notify);
        Rc::new(move || {
            let r = range.get_untracked();
            if r.valid {
                let target = effective_preview.get_untracked();
                let current = selected_date.get_untracked();
                if target.is_some() && target != current {
                    notify(target);
                }
            }
            change_open(false);
        })
    };
    let on_accept_key: Rc<dyn Fn()> = Rc::clone(&on_accept);

    let hovered = signal(false);
    let pressed = signal(false);
    effect(move || {
        if settings.disabled.get() {
            hovered.set(false);
            pressed.set(false);
        }
    });

    let field_anchor = element_ref();
    let flyout_ref = element_ref();
    let day_ref = element_ref();
    let month_ref = element_ref();
    let year_ref = element_ref();
    let field_center = signal(0.0_f32);
    watch_measure(
        move || field_anchor.node(),
        move |measurement: &Measurement, _root: Size<Points>| {
            let center = measurement.page.y.0 + measurement.frame.size.height.0 / 2.0;
            if (field_center.get_untracked() - center).abs() > 0.05 {
                field_center.set(center);
            }
        },
    );
    let field_width = signal(FIELD_MIN_WIDTH);
    let width_prop: Prop<f32> =
        computed(move || field_width.get().clamp(FIELD_MIN_WIDTH, FIELD_MAX_WIDTH)).into();

    let field_content = {
        dynamic(move || {
            let fields = visible.get();
            let loc = locale.get();
            let selected = selected_date.get();
            let language = settings.language.get();
            let disabled = settings.disabled;
            let divider_color = if p.high_contrast { p.ink } else { p.border };
            let mut row = view().flex().flex_row().items_center().w_full().h_full();
            for (index, field) in fields.iter().enumerate() {
                if index > 0 {
                    row = row.child(
                        view()
                            .flex_none()
                            .w(px(2.0))
                            .h_full()
                            .bg(divider_color)
                            .accessibility_elements_hidden(true),
                    );
                }
                let (value, placeholder) = match selected {
                    Some(d) => {
                        let template = match field {
                            DateField::Day => settings.day_format.get(),
                            DateField::Month => settings.month_format.get(),
                            DateField::Year => settings.year_format.get(),
                        };
                        (
                            SharedString::from(loc.0.format(d, Some(template.as_str()))),
                            false,
                        )
                    }
                    None => (placeholder_for(language, *field), true),
                };
                let weight = column_weight(*field);
                let text_color = move || {
                    if disabled.get() {
                        p.disabled_text
                    } else if placeholder {
                        p.muted
                    } else {
                        p.ink
                    }
                };
                let label = text(value)
                    .pt(px(3.0))
                    .pb(px(6.0))
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .truncate()
                    .text_color(text_color);
                let cell = match field {
                    DateField::Month => view()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_start()
                        .pl(px(10.0))
                        .pr(px(0.0))
                        .flex_grow(weight)
                        .min_w(px(0.0))
                        .h_full()
                        .child(label),
                    DateField::Day | DateField::Year => view()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .flex_grow(weight)
                        .min_w(px(0.0))
                        .h_full()
                        .child(label),
                };
                row = row.child(cell);
            }
            row
        })
    };

    let value_text: Prop<SharedString> = computed(move || match selected_date.get() {
        Some(d) => {
            let loc = locale.get();
            SharedString::from(loc.0.format(d, Some("day month.full year")))
        }
        None => SharedString::from(""),
    })
    .into();

    let motion = PickerMotion::new();
    let mounted = signal(is_open.get_untracked());
    let closing = signal(false);
    let was_open = signal(false);
    // A fresh open starts its transition in `on_position`, once the placed
    // flyout gives the real `OffsetFromCenter` (clamped flyouts differ from
    // the unclamped -20.5 DIP). Reopening during the close fade keeps the
    // mounted flyout and its offset, so it retargets immediately.
    let open_pending = signal(false);

    effect(move || {
        let open = is_open.get();
        let was = was_open.get_untracked();
        if open == was {
            return;
        }
        was_open.set(open);
        let reduced = untracked(|| theme.reduced_motion());
        if open {
            let was_closing = closing.get_untracked();
            mounted.set(true);
            closing.set(false);
            preview.set(selected_date.get_untracked());
            field_anchor.focus_back_origin();
            if reduced {
                open_pending.set(false);
                motion.snap(PickerFrame::open_end(motion.offset()));
            } else if was_closing {
                open_pending.set(false);
                let offset = motion.offset();
                motion.open(motion.value(), offset);
            } else {
                open_pending.set(true);
            }
            let first = untracked(|| visible.get().first().copied());
            after_render(move || {
                if let Some(field) = first {
                    let target = field_ref(field, day_ref, month_ref, year_ref);
                    target.focus();
                }
            });
        } else {
            open_pending.set(false);
            if reduced {
                closing.set(true);
                after_render(move || {
                    field_anchor.focus_back(flyout_ref);
                    closing.set(false);
                    mounted.set(false);
                    motion.frame().set(PickerFrame::OPEN_END);
                });
            } else {
                closing.set(true);
                let from = motion.value();
                let offset = motion.offset();
                motion.close(
                    PickerFrame {
                        scale: from.scale,
                        opacity: from.opacity,
                        clipped: true,
                        offset,
                    },
                    offset,
                    move || {
                        closing.set(false);
                        mounted.set(false);
                        motion.frame().set(PickerFrame::OPEN_END);
                    },
                );
                after_render(move || field_anchor.focus_back(flyout_ref));
            }
        }
    });

    effect(move || {
        if !theme.reduced_motion() {
            return;
        }
        if is_open.get_untracked() {
            open_pending.set(false);
            mounted.set(true);
            closing.set(false);
            motion.snap(PickerFrame::OPEN_END);
        } else if closing.get_untracked() {
            open_pending.set(false);
            closing.set(false);
            mounted.set(false);
            motion.snap(PickerFrame::OPEN_END);
        }
    });

    let disabled = settings.disabled;
    let header = settings.header;
    let field = picker_field(
        p,
        header,
        disabled,
        is_open,
        change_open,
        value_text,
        field_anchor,
        field_width,
        hovered,
        pressed,
        FIELD_MIN_WIDTH,
        field_content,
    );

    let overlay_el = when(
        move || mounted.get(),
        move || {
            let p = p;
            let theme = theme;
            let settings = settings;
            let visible = visible;
            let on_year = Rc::clone(&on_year);
            let on_month = Rc::clone(&on_month);
            let on_day = Rc::clone(&on_day);
            let on_accept_key = Rc::clone(&on_accept_key);
            let on_accept = Rc::clone(&on_accept);
            let on_dismiss = Rc::clone(&on_dismiss);
            let content = dynamic(move || {
                let fields = visible.get();
                let language = settings.language.get();
                let mut row = view().flex().flex_row().w_full().h_full();
                for (index, field) in fields.iter().enumerate() {
                    if index > 0 {
                        row = row.child(
                            view()
                                .flex_none()
                                .w(px(2.0))
                                .h_full()
                                .bg(if p.high_contrast {
                                    p.ink
                                } else {
                                    p.section_border
                                })
                                .accessibility_elements_hidden(true),
                        );
                    }
                    let column_ref = field_ref(*field, day_ref, month_ref, year_ref);
                    let prev_ref = index
                        .checked_sub(1)
                        .map(|i| field_ref(fields[i], day_ref, month_ref, year_ref));
                    let next_ref = fields
                        .get(index + 1)
                        .map(|next| field_ref(*next, day_ref, month_ref, year_ref));
                    let (items, selected, looping, align_left, on_change) = match field {
                        DateField::Day => {
                            (day_items, day_selected, true, false, Rc::clone(&on_day))
                        }
                        DateField::Month => (
                            month_items,
                            month_selected,
                            true,
                            true,
                            Rc::clone(&on_month),
                        ),
                        DateField::Year => {
                            (year_items, year_selected, false, false, Rc::clone(&on_year))
                        }
                    };
                    let selector = looping_selector(
                        p,
                        theme,
                        column_label(language, *field),
                        items,
                        selected,
                        looping,
                        align_left,
                        on_change,
                        Rc::clone(&on_accept_key),
                        column_ref,
                        prev_ref,
                        next_ref,
                    );
                    row = row.child(
                        view()
                            .flex_grow(column_weight(*field))
                            .min_w(px(0.0))
                            .h_full()
                            .child(selector),
                    );
                }
                row
            });
            let presenter = picker_presenter(
                p,
                motion.frame(),
                width_prop,
                content,
                on_accept,
                on_dismiss,
                (4.0, 2.0),
                (2.0, 4.0),
                flyout_ref,
            );
            overlay()
                .anchor(&field_anchor)
                .placement(Placement::Top)
                .offset(px(FLYOUT_TOP_OFFSET))
                .margin(px(FLYOUT_MARGIN))
                .closing(closing)
                .pointer_events(move || {
                    if closing.get() {
                        PointerEvents::None
                    } else {
                        PointerEvents::Auto
                    }
                })
                .on_position(move |pos: &OverlayPosition| {
                    let flyout_center = pos.bounds.origin.y.0 + pos.bounds.size.height.0 / 2.0;
                    let offset = field_center.get_untracked() - flyout_center;
                    motion.set_offset(offset);
                    if open_pending.get_untracked() {
                        open_pending.set(false);
                        if is_open.get_untracked() && !closing.get_untracked() {
                            if untracked(|| theme.reduced_motion()) {
                                motion.snap(PickerFrame::open_end(offset));
                            } else {
                                motion.open(PickerFrame::open_start(offset), offset);
                            }
                        }
                    }
                })
                .on_press_outside(move |_: &Point<Points>| dismiss())
                .on_cancel(dismiss)
                .child(presenter)
        },
    );

    view().flex_col().w_full().child(field).child(overlay_el)
}
