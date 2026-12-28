//! WinUI's CalendarDatePicker: a date field that opens a CalendarView flyout.
//!
//! The field and its states follow CalendarDatePicker_themeresources.xaml;
//! the flyout reuses [`super::calendar_view`] inside the shared anchored
//! overlay, with WinUI's PopupThemeTransition timing.

use std::rc::Rc;

use chrono::{Datelike, Local};
use nsh_core::{
    AccessibilityValue, MouseEvent,
    element::{ImageSrc, after_render, element_ref, overlay, svg},
    prelude::*,
};

use super::calendar_view::{
    CalendarDate, CalendarIdentifier, CalendarLanguage, CalendarSelectionMode, CalendarViewRange,
    CalendarViewSettings, fluent_calendar_view_with,
};
use super::menu_state::menu_state;
use crate::{
    FluentTheme,
    icons::{IconStyle, icon_variant},
    theme::Palette,
};

/// WinUI's `CalendarDatePicker` popup transition: PopupThemeTransition
/// slides 50 DIP and fades in after an 83 ms hold, and fades out in 83 ms.
const SHOW_TRANSLATE_MS: f32 = 367.0;
const SHOW_OPACITY_MS: f32 = 83.0;
const SHOW_OPACITY_DELAY_MS: u64 = 83;
const HIDE_OPACITY_MS: f32 = 83.0;
const TRANSLATE_DISTANCE: f32 = 50.0;
const SHOW_CURVE: Easing = Easing::Bezier(0.1, 0.9, 0.2, 1.0);

const FLYOUT_RADIUS: f32 = 8.0;
const FLYOUT_GAP: f32 = 4.0;
const FLYOUT_MARGIN: f32 = 4.0;
const FLYOUT_SHADOW_DEPTH: f32 = 32.0;
const FIELD_HEIGHT: f32 = 32.0;
const FIELD_RADIUS: f32 = 4.0;
const GLYPH_COLUMN: f32 = 32.0;
const GLYPH_SIZE: f32 = 12.0;

#[cfg(test)]
mod tests;

fn translate_from(placement: Placement) -> f32 {
    if placement == Placement::Top {
        TRANSLATE_DISTANCE
    } else {
        -TRANSLATE_DISTANCE
    }
}

/// WinUI `CalendarDatePicker`'s properties beyond the date and its change
/// callback.
///
/// The date anchors (`today`) are read once on construction; the locale,
/// bounds, labels and disabled state follow their [`Prop`]s.
#[derive(Clone, Copy)]
pub struct CalendarDatePickerSettings {
    /// `Header`: the label above the field. `None` hides it.
    pub header: Prop<Option<SharedString>>,
    /// `PlaceholderText`: shown while there is no date.
    pub placeholder: Prop<SharedString>,
    /// `DateFormat`: a Windows date-time template (`{year.full}-{month.integer(2)}-{day.integer(2)}`).
    /// `None` or empty uses the locale's short date.
    pub date_format: Prop<Option<SharedString>>,
    /// The locale used for the date text and the calendar.
    pub language: Prop<CalendarLanguage>,
    /// `CalendarIdentifier`: the calendar the flyout displays. Public dates
    /// stay Gregorian.
    pub identifier: Prop<CalendarIdentifier>,
    /// The date highlighted as today in the flyout.
    pub today: CalendarDate,
    /// `MinDate`. `None` uses January 1 of `today`'s year minus 100.
    pub min_date: Prop<Option<CalendarDate>>,
    /// `MaxDate`. `None` uses December 31 of `today`'s year plus 100.
    pub max_date: Prop<Option<CalendarDate>>,
    /// `IsGroupLabelVisible`: show month or year labels in the flyout grid.
    pub group_labels: Prop<bool>,
    /// `IsOutOfScopeEnabled`: show the adjacent months' days in the flyout.
    pub out_of_scope: Prop<bool>,
    /// `IsEnabled`.
    pub disabled: Prop<bool>,
}

impl Default for CalendarDatePickerSettings {
    fn default() -> Self {
        Self {
            header: Prop::from(None),
            placeholder: Prop::from(SharedString::from("select a date")),
            date_format: Prop::from(None),
            language: Prop::from(CalendarLanguage::English),
            identifier: Prop::from(CalendarIdentifier::Gregorian),
            today: Local::now().date_naive(),
            min_date: Prop::from(None),
            max_date: Prop::from(None),
            group_labels: Prop::from(false),
            out_of_scope: Prop::from(true),
            disabled: Prop::from(false),
        }
    }
}

impl CalendarDatePickerSettings {
    /// WinUI's defaults: no header, `"select a date"`, the locale's short date,
    /// English/Gregorian, a range of ±100 years around today, no group
    /// labels, adjacent-month days shown, enabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Header`.
    pub fn header(mut self, header: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.header = header.into();
        self
    }

    /// `PlaceholderText`.
    pub fn placeholder(mut self, placeholder: impl Into<Prop<SharedString>>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// `DateFormat`.
    pub fn date_format(mut self, format: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.date_format = format.into();
        self
    }

    /// The locale used for formatting and the calendar grid.
    pub fn language(mut self, language: impl Into<Prop<CalendarLanguage>>) -> Self {
        self.language = language.into();
        self
    }

    /// `CalendarIdentifier`.
    pub fn identifier(mut self, identifier: impl Into<Prop<CalendarIdentifier>>) -> Self {
        self.identifier = identifier.into();
        self
    }

    /// The date highlighted as today.
    pub fn today(mut self, today: CalendarDate) -> Self {
        self.today = today;
        self
    }

    /// `MinDate`.
    pub fn min_date(mut self, min: impl Into<Prop<Option<CalendarDate>>>) -> Self {
        self.min_date = min.into();
        self
    }

    /// `MaxDate`.
    pub fn max_date(mut self, max: impl Into<Prop<Option<CalendarDate>>>) -> Self {
        self.max_date = max.into();
        self
    }

    /// `MinDate` and `MaxDate` together.
    pub fn range(
        self,
        min: impl Into<Prop<Option<CalendarDate>>>,
        max: impl Into<Prop<Option<CalendarDate>>>,
    ) -> Self {
        self.min_date(min).max_date(max)
    }

    /// `IsGroupLabelVisible`.
    pub fn group_labels(mut self, visible: impl Into<Prop<bool>>) -> Self {
        self.group_labels = visible.into();
        self
    }

    /// `IsOutOfScopeEnabled`.
    pub fn out_of_scope(mut self, enabled: impl Into<Prop<bool>>) -> Self {
        self.out_of_scope = enabled.into();
        self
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
fn default_min(today: CalendarDate) -> CalendarDate {
    let year = (today.year() - 100).max(1);
    CalendarDate::from_ymd_opt(year, 1, 1).unwrap_or_else(first_date)
}
fn default_max(today: CalendarDate) -> CalendarDate {
    let year = (today.year() + 100).min(9999);
    CalendarDate::from_ymd_opt(year, 12, 31).unwrap_or_else(last_date)
}

#[derive(Clone)]
struct DisplayCalendar(Rc<crate::globalization::Calendar>);
impl PartialEq for DisplayCalendar {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// WinUI's `CalendarDatePicker`: a field showing the chosen date (or its
/// placeholder) that opens a CalendarView flyout below it.
///
/// `date` is the value shown; `change` receives the next value — a date
/// picked in the flyout, `None` when the chosen day is picked again, or the
/// coerced date when `date` lies outside the bounds. The caller owns the
/// value. Picking a day closes the flyout; picking the chosen day again
/// clears the date and keeps the flyout open, as WinUI does.
///
/// The flyout is anchored below the field with WinUI's PopupThemeTransition
/// (367 ms slide and delayed 83 ms fade in; 83 ms fade out), honours
/// reduced motion, closes on Escape or an outside press, and returns focus
/// to the field.
pub fn fluent_calendar_date_picker(
    date: impl Into<Prop<Option<CalendarDate>>>,
    settings: CalendarDatePickerSettings,
    change: impl Fn(Option<CalendarDate>) + 'static,
) -> impl IntoElement {
    fluent_calendar_date_picker_with_open(date, settings, None, false, |_| {}, change)
}

/// [`fluent_calendar_date_picker`] with controlled or initially open flyout
/// state, like a menu button.
///
/// `open` is the controlled value; requests that differ call
/// `on_open_change` first, and `None` lets the control keep its own state.
pub fn fluent_calendar_date_picker_with_open(
    date: impl Into<Prop<Option<CalendarDate>>>,
    settings: CalendarDatePickerSettings,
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
        DisplayCalendar(Rc::new(crate::globalization::Calendar::new(
            settings.language.get(),
            settings.identifier.get(),
        )))
    });
    let bounds = computed(move || {
        let min = settings
            .min_date
            .get()
            .unwrap_or_else(|| default_min(settings.today));
        let max = settings
            .max_date
            .get()
            .unwrap_or_else(|| default_max(settings.today));
        let min = bounded(min);
        let max = bounded(max);
        (min.min(max), min.max(max))
    });
    let effective_date = computed(move || {
        let (min, max) = bounds.get();
        date.get().map(|d| bounded(d).clamp(min, max))
    });
    {
        let notify = Rc::clone(&notify);
        effect(move || {
            let raw = date.get();
            let current = effective_date.get();
            if let Some(d) = raw
                && Some(d) != current
            {
                notify(current);
            }
        });
    }
    let has_date = computed(move || effective_date.get().is_some());
    let display_text = computed(move || match effective_date.get() {
        Some(d) => {
            let format = settings.date_format.get();
            let template = format.as_deref().filter(|s| !s.is_empty());
            SharedString::from(locale.get().0.format(d, template))
        }
        None => settings.placeholder.get(),
    });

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
    let grid_ref = element_ref();

    // `when` reads this instead of `is_open || closing`: user effects run
    // after region bindings, so setting `closing` in the effect below would
    // leave one commit with both false and unmount the live overlay before
    // remounting it for the fade (a visible window blink on every close).
    let mounted = signal(is_open.get_untracked());
    let closing = signal(false);
    let positioned = signal(false);
    let y = animated_value(0.0);
    let opacity = animated_value(0.0);
    let generation = signal(0u64);
    let was_open = signal(false);

    effect(move || {
        let open = is_open.get();
        let was = was_open.get_untracked();
        if open == was {
            return;
        }
        was_open.set(open);
        let reduced = untracked(|| theme.reduced_motion());
        let id = generation.get_untracked().wrapping_add(1);
        generation.set(id);
        if open {
            let was_closing = closing.get_untracked();
            mounted.set(true);
            closing.set(false);
            y.stop();
            opacity.stop();
            field_anchor.focus_back_origin();
            if reduced {
                y.set(0.0);
                opacity.set(1.0);
                positioned.set(true);
            } else if was_closing {
                // PopupThemeTransition interrupted while hiding: continue
                // from the live values towards the shown state.
                y.timing(0.0, SHOW_TRANSLATE_MS, SHOW_CURVE);
                opacity.timing(1.0, SHOW_OPACITY_MS, Easing::Linear);
            } else {
                positioned.set(false);
                y.set(-TRANSLATE_DISTANCE);
                opacity.set(0.0);
            }
            after_render(move || grid_ref.focus());
        } else {
            y.stop();
            if reduced {
                // Keep the overlay mounted through this commit so focus can
                // return from it; the next commit unmounts it.
                closing.set(true);
                after_render(move || {
                    field_anchor.focus_back(flyout_ref);
                    closing.set(false);
                    positioned.set(false);
                    mounted.set(false);
                    y.set(-TRANSLATE_DISTANCE);
                    opacity.set(0.0);
                });
            } else {
                // PopupThemeTransition's hide storyboard holds translation at
                // zero: an interrupted slide settles before the fade.
                y.set(0.0);
                closing.set(true);
                let end = opacity.timing(0.0, HIDE_OPACITY_MS, Easing::Linear);
                after_render(move || field_anchor.focus_back(flyout_ref));
                spawn(async move {
                    if end.await && generation.get_untracked() == id && closing.get_untracked() {
                        closing.set(false);
                        positioned.set(false);
                        mounted.set(false);
                    }
                });
            }
        }
    });

    // Turning reduced motion on while open or closing snaps to the end state.
    effect(move || {
        if !theme.reduced_motion() {
            return;
        }
        let id = generation.get_untracked().wrapping_add(1);
        generation.set(id);
        y.stop();
        opacity.stop();
        if is_open.get_untracked() {
            mounted.set(true);
            closing.set(false);
            positioned.set(true);
            y.set(0.0);
            opacity.set(1.0);
        } else if closing.get_untracked() {
            closing.set(false);
            positioned.set(false);
            mounted.set(false);
            y.set(-TRANSLATE_DISTANCE);
            opacity.set(0.0);
        }
    });

    let header = settings.header;
    let disabled = settings.disabled;
    let selected = computed(move || has_date.get() && !settings.disabled.get());
    let glyph = icon_variant("calendar", GLYPH_SIZE as u16, IconStyle::Regular, None)
        .expect("bundled calendar glyph")
        .svg_markup()
        .expect("valid calendar glyph SVG");

    let header_row = when(
        move || header.get().is_some(),
        move || {
            text(move || header.get().unwrap_or_default())
                .mb(px(8.0))
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(move || {
                    if disabled.get() {
                        p.disabled_text
                    } else {
                        p.ink
                    }
                })
        },
    );

    let expanded: Prop<Option<bool>> = computed(move || Some(is_open.get())).into();
    let trigger = {
        let change_open_toggle = change_open;
        let is_open_toggle = is_open;
        let header_prop = header;
        nsh_base::button()
            .element_ref(&field_anchor)
            .accessibility_label(header_prop)
            .disabled(disabled)
            .expanded(expanded)
            .has_popup(true)
            .accessibility_value(move || {
                Some(AccessibilityValue {
                    text: Some(display_text.get().as_str().into()),
                    ..AccessibilityValue::default()
                })
            })
            .relative()
            .group()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .min_h(px(FIELD_HEIGHT))
            .rounded(px(FIELD_RADIUS))
            .border(px(1.0))
            .border_color(move || {
                if p.high_contrast {
                    if disabled.get() {
                        p.disabled_text
                    } else if pressed.get() || hovered.get() {
                        p.action
                    } else {
                        p.ink
                    }
                } else {
                    p.border
                }
            })
            .border_t_color(move || {
                if p.high_contrast {
                    if disabled.get() {
                        p.disabled_text
                    } else if pressed.get() || hovered.get() {
                        p.action
                    } else {
                        p.ink
                    }
                } else if disabled.get() || pressed.get() {
                    p.border
                } else {
                    Palette::CONTROL_EDGE
                }
            })
            .border_b_color(move || {
                if p.high_contrast {
                    if disabled.get() {
                        p.disabled_text
                    } else if pressed.get() || hovered.get() {
                        p.action
                    } else {
                        p.ink
                    }
                } else if disabled.get() || pressed.get() {
                    p.border
                } else {
                    Palette::CONTROL_EDGE_STRONG
                }
            })
            .bg(move || {
                if disabled.get() {
                    if p.high_contrast {
                        p.surface
                    } else {
                        p.control_fill_disabled
                    }
                } else if pressed.get() {
                    if p.high_contrast {
                        p.surface
                    } else {
                        p.control_fill_pressed
                    }
                } else if hovered.get() {
                    p.control_fill_hover
                } else {
                    p.control_fill
                }
            })
            .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| {
                hovered.set(false);
                pressed.set(false);
            })
            .on_press_down(move || pressed.set(true))
            .on_press_up(move || pressed.set(false))
            .on_press(move || {
                if !disabled.get_untracked() {
                    change_open_toggle(!is_open_toggle.get_untracked());
                }
            })
            .child(
                view()
                    .absolute()
                    .inset(px(-4.0))
                    .rounded(px(7.0))
                    .border(px(2.0))
                    .border_color(p.focus)
                    .opacity(0.0)
                    .app_class("group-focus-visible:opacity-100")
                    .pointer_events(PointerEvents::None)
                    .accessibility_elements_hidden(true),
            )
            .child(
                text(move || display_text.get())
                    .pl(px(12.0))
                    .pb(px(2.0))
                    .flex_grow(1.0)
                    .min_w(px(0.0))
                    .truncate()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .text_color(move || {
                        if disabled.get() {
                            p.disabled_text
                        } else if p.high_contrast {
                            if selected.get() || pressed.get() || hovered.get() {
                                p.action
                            } else {
                                p.ink
                            }
                        } else if selected.get() {
                            p.ink
                        } else if pressed.get() {
                            p.muted
                        } else {
                            p.ink
                        }
                    })
                    .accessibility_elements_hidden(true),
            )
            .child(
                view()
                    .w(px(GLYPH_COLUMN))
                    .flex_none()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .pointer_events(PointerEvents::None)
                    .accessibility_elements_hidden(true)
                    .child(
                        svg(ImageSrc::svg_markup(&glyph))
                            .size(px(GLYPH_SIZE))
                            .text_color(move || {
                                if disabled.get() {
                                    p.disabled_text
                                } else if p.high_contrast {
                                    if selected.get() || pressed.get() || hovered.get() {
                                        p.action
                                    } else {
                                        p.ink
                                    }
                                } else if selected.get() {
                                    p.ink
                                } else {
                                    p.muted
                                }
                            }),
                    ),
            )
    };

    let selected_prop: Prop<Vec<CalendarDate>> =
        computed(move || effective_date.get().into_iter().collect()).into();
    let min_prop: Prop<Option<CalendarDate>> = computed(move || Some(bounds.get().0)).into();
    let max_prop: Prop<Option<CalendarDate>> = computed(move || Some(bounds.get().1)).into();

    view()
        .flex_col()
        .w_full()
        .child(header_row)
        .child(trigger)
        .child(when(
            move || mounted.get(),
            move || {
                let notify = Rc::clone(&notify);
                let on_pick = move |values: Vec<CalendarDate>| match values.first().copied() {
                    Some(d) => {
                        change_open(false);
                        notify(Some(d));
                    }
                    // Picking the chosen day clears the date and keeps the
                    // flyout open, as CalendarDatePicker::OnSelectedDatesChanged does.
                    None => notify(None),
                };
                let calendar = fluent_calendar_view_with(
                    selected_prop,
                    CalendarViewSettings {
                        today: settings.today,
                        display_date: Some(
                            effective_date.get_untracked().unwrap_or(settings.today),
                        ),
                        selection_mode: CalendarSelectionMode::Single.into(),
                        group_labels: settings.group_labels,
                        out_of_scope: settings.out_of_scope,
                        language: settings.language,
                        identifier: settings.identifier,
                        disabled: settings.disabled,
                    },
                    CalendarViewRange {
                        min: Some(min_prop),
                        max: Some(max_prop),
                    },
                    Some(grid_ref),
                    false,
                    on_pick,
                );
                overlay()
                    .anchor(&field_anchor)
                    .placement(Placement::Bottom)
                    .offset(px(FLYOUT_GAP))
                    .margin(px(FLYOUT_MARGIN))
                    .closing(closing)
                    .pointer_events(move || {
                        if closing.get() {
                            PointerEvents::None
                        } else {
                            PointerEvents::Auto
                        }
                    })
                    .on_press_outside(move |_: &Point<Points>| change_open(false))
                    .on_cancel(move || change_open(false))
                    .on_position(move |pos: &OverlayPosition| {
                        if positioned.get_untracked() {
                            return;
                        }
                        positioned.set(true);
                        if closing.get_untracked() || !is_open.get_untracked() {
                            return;
                        }
                        let id = generation.get_untracked();
                        if untracked(|| theme.reduced_motion()) {
                            y.set(0.0);
                            opacity.set(1.0);
                            return;
                        }
                        y.set(translate_from(pos.placement));
                        opacity.set(0.0);
                        // Both animations start from the same frame: the
                        // slide immediately, the fade after WinUI's 83 ms hold.
                        request_animation_frame(move |_| {
                            if generation.get_untracked() == id
                                && is_open.get_untracked()
                                && !closing.get_untracked()
                            {
                                y.timing(0.0, SHOW_TRANSLATE_MS, SHOW_CURVE);
                                opacity.timing_with(
                                    1.0,
                                    Timing {
                                        duration_ms: SHOW_OPACITY_MS,
                                        easing: Easing::Linear,
                                        delay_ms: SHOW_OPACITY_DELAY_MS as f32,
                                        frame_rate: None,
                                    },
                                );
                            }
                        });
                    })
                    .child(
                        // CalendarDatePicker clears the FlyoutPresenter's
                        // border and lets the inner CalendarView own its 1 DIP
                        // border (2 DIP only on the generic flyout presenter),
                        // with the flyout's 8 DIP overlap radius.
                        view()
                            .rounded(px(FLYOUT_RADIUS))
                            .border(px(1.0))
                            .border_color(p.border)
                            .bg(p.surface)
                            .overflow_hidden()
                            .style_with(move |s| p.theme_shadow(s, FLYOUT_SHADOW_DEPTH))
                            .bind_translate_y(&y)
                            .bind_opacity(&opacity)
                            .element_ref(&flyout_ref)
                            .child(calendar),
                    )
            },
        ))
}
