//! WinUI's `TimePicker`: an hour/minute/(period) field that opens the
//! looping-selector flyout centred over the field.
//!
//! The field, flyout presenter, accept/dismiss row, looping selectors and
//! `PickerFlyoutThemeTransition` motion are shared with DatePicker through
//! [`super::picker`]. The flyout edits a preview; Accept commits it and
//! Dismiss, Escape or an outside press discards it.

use std::rc::Rc;

use chrono::{Local, NaiveTime, Timelike};
use nsh_core::{
    element::{after_render, element_ref, overlay, watch_measure},
    prelude::*,
};

use super::calendar_view::CalendarLanguage;
use super::menu_state::menu_state;
use super::picker::{
    FLYOUT_MARGIN, FLYOUT_TOP_OFFSET, PickerFrame, PickerMotion, looping_selector, picker_field,
    picker_presenter,
};
use crate::globalization::{Calendar as Locale, CalendarIdentifier, TimeField};
use crate::theme::FluentTheme;

pub use crate::globalization::ClockIdentifier;
pub use chrono::NaiveTime as TimeOfDay;

const FIELD_MIN_WIDTH: f32 = 242.0;
const FIELD_MAX_WIDTH: f32 = 456.0;

#[cfg(test)]
mod tests;

/// `TimePicker`'s properties beyond the selected time and its change callback.
///
/// `clock`, `minute_increment`, `language`, `header` and `disabled` follow
/// their [`Prop`]s.
#[derive(Clone, Copy)]
pub struct TimePickerSettings {
    /// `Header`: the label above the field. `None` hides it.
    pub header: Prop<Option<SharedString>>,
    /// `ClockIdentifier`: the clock shown by the field and flyout.
    pub clock: Prop<ClockIdentifier>,
    /// `MinuteIncrement`: `0..=59`; `0` shows only minute `00`.
    pub minute_increment: Prop<u32>,
    /// The locale used for formatting, field order and placeholders.
    pub language: Prop<CalendarLanguage>,
    /// `IsEnabled`.
    pub disabled: Prop<bool>,
}

impl Default for TimePickerSettings {
    fn default() -> Self {
        Self {
            header: Prop::from(None),
            clock: Prop::from(ClockIdentifier::System),
            minute_increment: Prop::from(1_u32),
            language: Prop::from(CalendarLanguage::English),
            disabled: Prop::from(false),
        }
    }
}

impl TimePickerSettings {
    /// WinUI's defaults: no header, system clock, 1-minute increment,
    /// English and enabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Header`.
    pub fn header(mut self, header: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.header = header.into();
        self
    }

    /// `ClockIdentifier`.
    pub fn clock(mut self, clock: impl Into<Prop<ClockIdentifier>>) -> Self {
        self.clock = clock.into();
        self
    }

    /// `MinuteIncrement`.
    pub fn minute_increment(mut self, increment: impl Into<Prop<u32>>) -> Self {
        self.minute_increment = increment.into();
        self
    }

    /// The locale used for formatting, field order and placeholders.
    pub fn language(mut self, language: impl Into<Prop<CalendarLanguage>>) -> Self {
        self.language = language.into();
        self
    }

    /// `IsEnabled`.
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

fn adjusted_increment(raw: u32) -> u32 {
    match raw {
        0 => 60,
        1..=59 => raw,
        _ => 59,
    }
}

fn coerce_time(time: NaiveTime, raw_increment: u32) -> NaiveTime {
    let step = adjusted_increment(raw_increment);
    let minute = if step >= 60 {
        0
    } else {
        (time.minute() / step) * step
    };
    NaiveTime::from_hms_opt(time.hour(), minute, 0).expect("valid coerced time")
}

fn is_chinese(language: CalendarLanguage) -> bool {
    match language {
        CalendarLanguage::Chinese => true,
        CalendarLanguage::Tag(tag) => tag.starts_with("zh"),
        _ => false,
    }
}

fn placeholder_for(language: CalendarLanguage, field: TimeField) -> SharedString {
    let zh = is_chinese(language);
    SharedString::from(match (field, zh) {
        (TimeField::Hour, false) => "hour",
        (TimeField::Minute, false) => "minute",
        (TimeField::Period, false) => "AM",
        (TimeField::Hour, true) => "小时",
        (TimeField::Minute, true) => "分钟",
        (TimeField::Period, true) => "上午",
    })
}

fn column_label(language: CalendarLanguage, field: TimeField) -> SharedString {
    let zh = is_chinese(language);
    SharedString::from(match (field, zh) {
        (TimeField::Hour, false) => "Hour",
        (TimeField::Minute, false) => "Minute",
        (TimeField::Period, false) => "Period",
        (TimeField::Hour, true) => "小时",
        (TimeField::Minute, true) => "分钟",
        (TimeField::Period, true) => "时段",
    })
}

fn visual_fields(locale: &Locale, clock: ClockIdentifier, twelve: bool) -> Vec<TimeField> {
    let order = locale.time_order(clock);
    let mut fields = order.fields;
    if order.rtl {
        // WinUI swaps the hour and minute positions before right-to-left
        // layout so the visual order becomes period/hour/minute.
        let hour = fields.iter().position(|field| *field == TimeField::Hour);
        let minute = fields.iter().position(|field| *field == TimeField::Minute);
        if let (Some(hour), Some(minute)) = (hour, minute) {
            fields.swap(hour, minute);
        }
        fields.reverse();
    }
    fields
        .into_iter()
        .filter(|field| *field != TimeField::Period || twelve)
        .collect()
}

fn format_field(
    locale: &Locale,
    time: NaiveTime,
    field: TimeField,
    clock: ClockIdentifier,
) -> SharedString {
    let template = match field {
        TimeField::Hour => "{hour.integer(1)}",
        TimeField::Minute => "{minute.integer(2)}",
        TimeField::Period => "{period.abbreviated(2)}",
    };
    SharedString::from(locale.format_time(time, Some(template), clock))
}

fn period_text(locale: &Locale, time: NaiveTime, zh: bool) -> SharedString {
    let text = locale.format_time(
        time,
        Some("{period.abbreviated(2)}"),
        ClockIdentifier::TwelveHour,
    );
    if text.is_empty() {
        SharedString::from(match (time.hour() < 12, zh) {
            (true, false) => "AM",
            (false, false) => "PM",
            (true, true) => "上午",
            (false, true) => "下午",
        })
    } else {
        SharedString::from(text)
    }
}

fn field_ref(
    field: TimeField,
    hour_ref: ElementRef,
    minute_ref: ElementRef,
    period_ref: ElementRef,
) -> ElementRef {
    match field {
        TimeField::Hour => hour_ref,
        TimeField::Minute => minute_ref,
        TimeField::Period => period_ref,
    }
}

#[derive(Clone)]
struct DisplayCalendar(Rc<Locale>);
impl PartialEq for DisplayCalendar {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// WinUI's `TimePicker`: an hour/minute/(period) field that opens a
/// looping-selector flyout centred over it.
///
/// `time` is the committed time; the flyout edits a preview that is committed
/// only by Accept (or Enter/Space/Alt+Up/Alt+Down in a column). Dismiss,
/// Escape and outside presses discard the preview. With no selected time the
/// field shows localized placeholders and the flyout starts at the current
/// local time coerced to the minute increment. Seconds are ignored and
/// minutes are rounded down to the increment; coerced values are reported
/// through `change`.
pub fn fluent_time_picker(
    time: impl Into<Prop<Option<NaiveTime>>>,
    settings: TimePickerSettings,
    change: impl Fn(Option<NaiveTime>) + 'static,
) -> impl IntoElement {
    fluent_time_picker_with_open(time, settings, None, false, |_| {}, change)
}

/// [`fluent_time_picker`] with controlled or initially open flyout state,
/// like a menu button.
pub fn fluent_time_picker_with_open(
    time: impl Into<Prop<Option<NaiveTime>>>,
    settings: TimePickerSettings,
    open: impl Into<Prop<Option<bool>>>,
    default_open: bool,
    on_open_change: impl Fn(bool) + 'static,
    change: impl Fn(Option<NaiveTime>) + 'static,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let p = theme.palette();
    let time: Prop<Option<NaiveTime>> = time.into();
    let notify: Rc<dyn Fn(Option<NaiveTime>)> = Rc::new(change);
    let (is_open, change_open) = menu_state(
        open.into(),
        default_open,
        settings.disabled,
        Rc::new(on_open_change),
    );

    let locale = computed(move || {
        DisplayCalendar(Rc::new(Locale::new(
            settings.language.get(),
            CalendarIdentifier::Gregorian,
        )))
    });
    let twelve = computed(move || {
        let loc = locale.get();
        loc.0.clock_is_twelve_hour(settings.clock.get())
    });
    let selected_time = computed(move || {
        let increment = settings.minute_increment.get();
        time.get().map(|value| coerce_time(value, increment))
    });
    {
        let notify = Rc::clone(&notify);
        effect(move || {
            let increment = settings.minute_increment.get();
            if let Some(value) = time.get() {
                let coerced = coerce_time(value, increment);
                if coerced != value {
                    notify(Some(coerced));
                }
            }
        });
    }

    let preview = signal(Option::<NaiveTime>::None);
    let effective_preview = computed(move || {
        let increment = settings.minute_increment.get();
        let base = preview
            .get()
            .or_else(|| selected_time.get())
            .unwrap_or_else(|| Local::now().time());
        Some(coerce_time(base, increment))
    });

    let hour_items: Prop<Vec<SharedString>> = computed(move || {
        let loc = locale.get();
        let clock = settings.clock.get();
        let count = if loc.0.clock_is_twelve_hour(clock) {
            12
        } else {
            24
        };
        (0..count)
            .map(|hour| {
                format_field(
                    &loc.0,
                    NaiveTime::from_hms_opt(hour, 0, 0).expect("valid hour"),
                    TimeField::Hour,
                    clock,
                )
            })
            .collect()
    })
    .into();
    let minute_items: Prop<Vec<SharedString>> = computed(move || {
        let loc = locale.get();
        let clock = settings.clock.get();
        let step = adjusted_increment(settings.minute_increment.get());
        let mut items = Vec::new();
        let mut minute = 0_u32;
        loop {
            items.push(format_field(
                &loc.0,
                NaiveTime::from_hms_opt(0, minute, 0).expect("valid minute"),
                TimeField::Minute,
                clock,
            ));
            if step >= 60 {
                break;
            }
            minute += step;
            if minute > 59 {
                break;
            }
        }
        items
    })
    .into();
    let period_items: Prop<Vec<SharedString>> = computed(move || {
        let loc = locale.get();
        let zh = is_chinese(settings.language.get());
        vec![
            period_text(
                &loc.0,
                NaiveTime::from_hms_opt(0, 0, 0).expect("midnight"),
                zh,
            ),
            period_text(&loc.0, NaiveTime::from_hms_opt(12, 0, 0).expect("noon"), zh),
        ]
    })
    .into();

    let hour_index = computed(move || {
        let value = effective_preview
            .get()
            .unwrap_or_else(|| coerce_time(Local::now().time(), settings.minute_increment.get()));
        if twelve.get() {
            (value.hour() % 12) as usize
        } else {
            value.hour() as usize
        }
    });
    let minute_index = computed(move || {
        let value = effective_preview
            .get()
            .unwrap_or_else(|| coerce_time(Local::now().time(), settings.minute_increment.get()));
        let step = adjusted_increment(settings.minute_increment.get());
        (value.minute() / step) as usize
    });
    let period_index = computed(move || {
        let value = effective_preview
            .get()
            .unwrap_or_else(|| coerce_time(Local::now().time(), settings.minute_increment.get()));
        usize::from(value.hour() >= 12)
    });
    let hour_selected: Prop<usize> = hour_index.into();
    let minute_selected: Prop<usize> = minute_index.into();
    let period_selected: Prop<usize> = period_index.into();

    let on_hour: Rc<dyn Fn(usize)> = Rc::new(move |index: usize| {
        let increment = settings.minute_increment.get_untracked();
        let base = effective_preview
            .get_untracked()
            .unwrap_or_else(|| coerce_time(Local::now().time(), increment));
        let loc = locale.get_untracked();
        let clock = settings.clock.get_untracked();
        let hour = if loc.0.clock_is_twelve_hour(clock) {
            let display = if index == 0 { 12 } else { index as u32 };
            if base.hour() >= 12 {
                (display % 12) + 12
            } else {
                display % 12
            }
        } else {
            (index as u32).min(23)
        };
        let next = NaiveTime::from_hms_opt(hour, base.minute(), 0).expect("valid hour");
        preview.set(Some(next));
    });
    let on_minute: Rc<dyn Fn(usize)> = Rc::new(move |index: usize| {
        let increment = settings.minute_increment.get_untracked();
        let base = effective_preview
            .get_untracked()
            .unwrap_or_else(|| coerce_time(Local::now().time(), increment));
        let step = adjusted_increment(increment);
        let minute = if step >= 60 {
            0
        } else {
            ((index as u32) * step).min(59)
        };
        let next = NaiveTime::from_hms_opt(base.hour(), minute, 0).expect("valid minute");
        preview.set(Some(next));
    });
    let on_period: Rc<dyn Fn(usize)> = Rc::new(move |index: usize| {
        let increment = settings.minute_increment.get_untracked();
        let base = effective_preview
            .get_untracked()
            .unwrap_or_else(|| coerce_time(Local::now().time(), increment));
        let hour = if index == 0 {
            if base.hour() >= 12 {
                base.hour() - 12
            } else {
                base.hour()
            }
        } else if base.hour() < 12 {
            base.hour() + 12
        } else {
            base.hour()
        };
        let next = NaiveTime::from_hms_opt(hour, base.minute(), 0).expect("valid hour");
        preview.set(Some(next));
    });

    let dismiss = move || {
        change_open(false);
    };
    let on_dismiss: Rc<dyn Fn()> = Rc::new(dismiss);
    let on_accept: Rc<dyn Fn()> = {
        let notify = Rc::clone(&notify);
        Rc::new(move || {
            if let Some(target) = effective_preview.get_untracked() {
                let current = selected_time.get_untracked();
                if Some(target) != current {
                    notify(Some(target));
                }
            }
            change_open(false);
        })
    };
    let on_accept_key: Rc<dyn Fn()> = Rc::clone(&on_accept);

    let hovered = signal(false);
    let pressed = signal(false);
    let field_anchor = element_ref();
    let flyout_ref = element_ref();
    let hour_ref = element_ref();
    let minute_ref = element_ref();
    let period_ref = element_ref();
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
            let loc = locale.get();
            let clock = settings.clock.get();
            let fields = visual_fields(&loc.0, clock, twelve.get());
            let selected = selected_time.get();
            let language = settings.language.get();
            let disabled = settings.disabled;
            let divider_color = if p.high_contrast { p.ink } else { p.border };
            let mut row = view().flex().flex_row().items_center().w_full().h_full();
            for (index, field) in fields.iter().enumerate() {
                if index > 0 {
                    row = row.child(
                        view()
                            .flex_none()
                            .w(px(1.0))
                            .h_full()
                            .bg(divider_color)
                            .accessibility_elements_hidden(true),
                    );
                }
                let (value, placeholder) = match selected {
                    Some(value) => (format_field(&loc.0, value, *field, clock), false),
                    None => (placeholder_for(language, *field), true),
                };
                let text_color = move || {
                    if disabled.get() {
                        p.disabled_text
                    } else if placeholder {
                        p.muted
                    } else {
                        p.ink
                    }
                };
                row = row.child(
                    view()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_center()
                        .flex_grow(1.0)
                        .min_w(px(0.0))
                        .h_full()
                        .child(
                            text(value)
                                .pt(px(3.0))
                                .pb(px(6.0))
                                .text_size(px(14.0))
                                .line_height(px(20.0))
                                .truncate()
                                .text_color(text_color),
                        ),
                );
            }
            row
        })
    };

    let value_text: Prop<SharedString> = computed(move || match selected_time.get() {
        Some(value) => {
            let loc = locale.get();
            SharedString::from(loc.0.format_time(value, None, settings.clock.get()))
        }
        None => SharedString::from(""),
    })
    .into();

    let motion = PickerMotion::new();
    let mounted = signal(is_open.get_untracked());
    let was_open = signal(false);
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
            mounted.set(true);
            let increment = settings.minute_increment.get_untracked();
            let base = selected_time
                .get_untracked()
                .unwrap_or_else(|| coerce_time(Local::now().time(), increment));
            preview.set(Some(base));
            field_anchor.focus_back_origin();
            if reduced {
                open_pending.set(false);
                motion.snap(PickerFrame::open_end(motion.offset()));
            } else {
                open_pending.set(true);
            }
            let loc = locale.get_untracked();
            let first = untracked(|| {
                visual_fields(
                    &loc.0,
                    settings.clock.get_untracked(),
                    loc.0.clock_is_twelve_hour(settings.clock.get_untracked()),
                )
                .first()
                .copied()
            });
            after_render(move || {
                if let Some(field) = first {
                    let target = field_ref(field, hour_ref, minute_ref, period_ref);
                    target.focus();
                }
            });
        } else {
            open_pending.set(false);
            motion.cancel();
            motion.frame().set(PickerFrame::OPEN_END);
            // Keep the flyout mounted through this commit so focus can return
            // from it; the next commit unmounts it. There is no close motion.
            after_render(move || {
                field_anchor.focus_back(flyout_ref);
                if !is_open.get_untracked() {
                    mounted.set(false);
                }
            });
        }
    });

    effect(move || {
        if !theme.reduced_motion() {
            return;
        }
        if is_open.get_untracked() {
            open_pending.set(false);
            mounted.set(true);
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
            let locale = locale;
            let twelve = twelve;
            let on_hour = Rc::clone(&on_hour);
            let on_minute = Rc::clone(&on_minute);
            let on_period = Rc::clone(&on_period);
            let on_accept_key = Rc::clone(&on_accept_key);
            let on_accept = Rc::clone(&on_accept);
            let on_dismiss = Rc::clone(&on_dismiss);
            let content = dynamic(move || {
                let loc = locale.get();
                let clock = settings.clock.get();
                let language = settings.language.get();
                let fields = visual_fields(&loc.0, clock, twelve.get());
                let mut row = view().flex().flex_row().w_full().h_full();
                for (index, field) in fields.iter().enumerate() {
                    if index > 0 {
                        row = row.child(
                            view()
                                .flex_none()
                                .w(px(1.0))
                                .h_full()
                                .bg(if p.high_contrast {
                                    p.ink
                                } else {
                                    p.section_border
                                })
                                .accessibility_elements_hidden(true),
                        );
                    }
                    let column_ref = field_ref(*field, hour_ref, minute_ref, period_ref);
                    let prev_ref = index
                        .checked_sub(1)
                        .map(|i| field_ref(fields[i], hour_ref, minute_ref, period_ref));
                    let next_ref = fields
                        .get(index + 1)
                        .map(|next| field_ref(*next, hour_ref, minute_ref, period_ref));
                    let (items, selected, looping, on_change) = match field {
                        TimeField::Hour => (hour_items, hour_selected, true, Rc::clone(&on_hour)),
                        TimeField::Minute => (
                            minute_items,
                            minute_selected,
                            settings.minute_increment.get() != 0,
                            Rc::clone(&on_minute),
                        ),
                        TimeField::Period => {
                            (period_items, period_selected, false, Rc::clone(&on_period))
                        }
                    };
                    let selector = looping_selector(
                        p,
                        theme,
                        column_label(language, *field),
                        items,
                        selected,
                        looping,
                        false,
                        on_change,
                        Rc::clone(&on_accept_key),
                        column_ref,
                        prev_ref,
                        next_ref,
                    );
                    row = row.child(
                        view()
                            .flex_grow(1.0)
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
                (2.0, 4.0),
                (2.0, 4.0),
                flyout_ref,
            );
            overlay()
                .anchor(&field_anchor)
                .placement(Placement::Top)
                .offset(px(FLYOUT_TOP_OFFSET))
                .margin(px(FLYOUT_MARGIN))
                .on_position(move |pos: &OverlayPosition| {
                    let flyout_center = pos.bounds.origin.y.0 + pos.bounds.size.height.0 / 2.0;
                    let offset = field_center.get_untracked() - flyout_center;
                    motion.set_offset(offset);
                    if open_pending.get_untracked() {
                        open_pending.set(false);
                        if is_open.get_untracked() {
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
