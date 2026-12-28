//! Inline calendar with controlled, potentially disjoint selection.
use super::{ButtonAppearance, CLEAR, fluent_icon_button, interaction};
use crate::globalization::Calendar as Locale;
pub use crate::globalization::{CalendarIdentifier, CalendarLanguage};
use crate::{
    FluentTheme,
    icons::{IconStyle, icon_variant},
};
pub use chrono::NaiveDate as CalendarDate;
use chrono::{Datelike, Days, Local};
use nsh_core::{
    KeyCapture,
    element::{ElementRef, Painter, canvas},
    keymap::{Key, Keystroke, Modifiers},
    prelude::*,
};
#[cfg(test)]
mod tests;
use std::rc::Rc;

/// How activating a day changes the proposed selection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CalendarSelectionMode {
    None,
    #[default]
    Single,
    Multiple,
}
/// Calendar options. The date anchors are read once on construction.
#[derive(Clone, Copy)]
pub struct CalendarViewSettings {
    pub today: CalendarDate,
    pub display_date: Option<CalendarDate>,
    pub selection_mode: Prop<CalendarSelectionMode>,
    pub group_labels: Prop<bool>,
    /// Dim dates belonging to the previous or next month.
    pub out_of_scope: Prop<bool>,
    pub language: Prop<CalendarLanguage>,
    pub identifier: Prop<CalendarIdentifier>,
    pub disabled: Prop<bool>,
}
impl Default for CalendarViewSettings {
    fn default() -> Self {
        Self {
            today: Local::now().date_naive(),
            display_date: None,
            selection_mode: CalendarSelectionMode::Single.into(),
            group_labels: true.into(),
            out_of_scope: true.into(),
            language: CalendarLanguage::English.into(),
            identifier: CalendarIdentifier::Gregorian.into(),
            disabled: false.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Mode {
    Month,
    Year,
    Decade,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Page {
    date: CalendarDate,
    mode: Mode,
}
fn date(year: i32, month: u32) -> CalendarDate {
    CalendarDate::from_ymd_opt(year, month, 1).unwrap()
}
fn bounded(d: CalendarDate) -> CalendarDate {
    d.clamp(date(1, 1), date(10000, 1).pred_opt().unwrap())
}
fn first_date() -> CalendarDate {
    date(1, 1)
}
fn last_date() -> CalendarDate {
    date(10000, 1).pred_opt().unwrap()
}

/// Optional inclusive date bounds shared with CalendarDatePicker.
#[derive(Clone, Copy, Default)]
pub(crate) struct CalendarViewRange {
    pub min: Option<Prop<Option<CalendarDate>>>,
    pub max: Option<Prop<Option<CalendarDate>>>,
}
impl CalendarViewRange {
    fn bounds(&self) -> (CalendarDate, CalendarDate) {
        let min = self
            .min
            .map_or_else(first_date, |p| p.get().unwrap_or_else(first_date));
        let max = self
            .max
            .map_or_else(last_date, |p| p.get().unwrap_or_else(last_date));
        let min = bounded(min);
        let max = bounded(max);
        (min.min(max), min.max(max))
    }
}
#[derive(Clone)]
struct DisplayCalendar(Rc<Locale>);
impl PartialEq for DisplayCalendar {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Page {
    fn decade(self, cal: &Locale) -> i32 {
        cal.parts(self.date).year.div_euclid(10) * 10
    }
    fn item(self, index: i32, cal: &Locale) -> CalendarDate {
        let d = self.date;
        match self.mode {
            Mode::Month => {
                let start = cal.month_start(d);
                let leading =
                    (start.weekday().num_days_from_sunday() + 7 - cal.first_weekday()) % 7;
                start - Days::new(leading.into()) + chrono::Duration::days(index.into())
            }
            Mode::Year => cal.shift_months(
                cal.year_start(d),
                index - cal.year_row_origin(d).rem_euclid(4),
            ),
            Mode::Decade => {
                let first = self.decade(cal);
                cal.shift_years(
                    cal.year_start(d),
                    first - (first - 2).rem_euclid(4) + index - cal.parts(d).year,
                )
            }
        }
    }
    fn row_height(self) -> f32 {
        if self.mode == Mode::Month { 40. } else { 70. }
    }
    fn rows_to(self, next: Self, cal: &Locale) -> i32 {
        if self.mode != next.mode || cal.is_native(self.date) != cal.is_native(next.date) {
            return 0;
        }
        let first = self.item(0, cal);
        let target = next.item(0, cal);
        // Leading grid cells may cross the native boundary before the anchor does.
        if cal.is_native(first) != cal.is_native(target) {
            return 0;
        }
        let delta = match self.mode {
            Mode::Month => (target - first).num_weeks() as i32,
            Mode::Year => {
                cal.year_row_origin(next.date).div_euclid(4)
                    - cal.year_row_origin(self.date).div_euclid(4)
            }
            Mode::Decade => (cal.parts(target).year - cal.parts(first).year) / 4,
        };
        if delta.unsigned_abs() > MAX_EXTRA_ROWS as u32 {
            0
        } else {
            delta
        }
    }
    fn step(self, n: i32, cal: &Locale) -> Self {
        let date = match self.mode {
            Mode::Month => cal.shift_months(self.date, n),
            Mode::Year => cal.shift_years(self.date, n),
            Mode::Decade => cal.shift_years(self.date, 10 * n),
        };
        Self {
            date: bounded(date),
            ..self
        }
    }
    fn up(self) -> Self {
        Self {
            mode: match self.mode {
                Mode::Month => Mode::Year,
                _ => Mode::Decade,
            },
            ..self
        }
    }
    fn down(self, d: CalendarDate, cal: &Locale) -> Self {
        match self.mode {
            Mode::Decade => Self {
                // Display years on opposite sides of a fallback boundary
                // have different epochs. The cell already has its civil date.
                date: if cal.is_native(self.date) != cal.is_native(d) {
                    d
                } else {
                    bounded(
                        cal.shift_years(self.date, cal.parts(d).year - cal.parts(self.date).year),
                    )
                },
                mode: Mode::Year,
            },
            Mode::Year => Self {
                date: bounded(cal.with_day(d, cal.parts(self.date).day)),
                mode: Mode::Month,
            },
            Mode::Month => Self { date: d, ..self },
        }
    }
    fn matches(self, d: CalendarDate, cal: &Locale) -> bool {
        match self.mode {
            Mode::Month => self.date == d,
            Mode::Year => cal.month_start(self.date) == cal.month_start(d),
            Mode::Decade => cal.parts(self.date).year == cal.parts(d).year,
        }
    }
    fn title(self, cal: &Locale) -> String {
        let p = cal.parts(self.date);
        match self.mode {
            Mode::Month => p.title.clone(),
            Mode::Year => p.year_label.clone(),
            Mode::Decade => {
                let first = self.decade(cal);
                format!("{first} - {}", first + 9)
            }
        }
    }
}

fn proposal(
    mode: CalendarSelectionMode,
    mut selected: Vec<CalendarDate>,
    d: CalendarDate,
) -> Option<Vec<CalendarDate>> {
    if mode == CalendarSelectionMode::None {
        return None;
    }
    let remove = selected.contains(&d);
    if mode == CalendarSelectionMode::Single {
        selected.clear()
    } else {
        selected.retain(|v| *v != d)
    }
    if !remove {
        selected.push(d)
    }
    Some(selected)
}

#[derive(Clone, Copy)]
struct Motion {
    header: AnimatedValue,
    opacity: AnimatedValue,
    scale: AnimatedValue,
    y: AnimatedValue,
    extra: Signal<(i32, i32)>,
    generation: Signal<u64>,
}
const CURVE: Easing = Easing::Bezier(0.4, 0., 0.2, 1.);
const MAX_EXTRA_ROWS: i32 = 12;
struct Transition {
    tracks: [(f32, f32, f32); 4],
    extra: (i32, i32),
    resume: bool,
}
fn transition(
    old: Page,
    new: Page,
    cal: &Locale,
    reduced: bool,
    (before, after): (i32, i32),
) -> Transition {
    let delta = if reduced { 0 } else { old.rows_to(new, cal) };
    let union = ((before + delta).max(0), (after - delta).max(0));
    let resume = delta != 0 && before + after > 0 && union.0 + union.1 <= MAX_EXTRA_ROWS;
    let extra = if resume {
        union
    } else {
        (delta.max(0), (-delta).max(0))
    };
    let zoom = old.mode != new.mode;
    let scale = if new.mode > old.mode { 1.29 } else { 0.84 };
    let y = delta as f32 * new.row_height();
    let track = |from, to, ms, enabled: bool| {
        if reduced || !enabled {
            (to, to, 0.)
        } else {
            (from, to, ms)
        }
    };
    Transition {
        extra,
        resume,
        tracks: [
            track(0., 1., 167., zoom),
            track(0., 1., 350., zoom),
            track(scale, 1., 350., zoom),
            track(y, 0., 300., delta != 0),
        ],
    }
}
impl Motion {
    fn new() -> Self {
        Self {
            header: animated_value(1.),
            opacity: animated_value(1.),
            scale: animated_value(1.),
            y: animated_value(0.),
            extra: signal((0, 0)),
            generation: signal(0),
        }
    }
    fn play(self, old: Page, new: Page, cal: &Locale, reduced: bool) {
        let generation = self.generation.get_untracked().wrapping_add(1);
        self.generation.set(generation);
        let Transition {
            tracks,
            extra,
            resume,
        } = transition(old, new, cal, reduced, self.extra.get_untracked());
        self.extra.set(extra);
        for (value, (from, to, ms)) in [self.header, self.opacity, self.scale, self.y]
            .into_iter()
            .zip(tracks)
        {
            value.stop();
            if ms == 0. {
                value.set(to)
            } else {
                if value == self.y && resume {
                    // Rebase on the compositor's live position, including a
                    // reversal between two frames. No async readback needed.
                    value.set_offset(from);
                    value.flatten_offset();
                } else {
                    value.set(from);
                }
                let end = value.timing(to, ms, CURVE);
                if value == self.y {
                    spawn(async move {
                        if end.await && self.generation.get_untracked() == generation {
                            self.extra.set((0, 0))
                        }
                    });
                }
            }
        }
    }
}
struct Calendar {
    theme: FluentTheme,
    settings: CalendarViewSettings,
    range: CalendarViewRange,
    locale: Memo<DisplayCalendar>,
    page: Signal<Page>,
    selected: Prop<Vec<CalendarDate>>,
    change: Box<dyn Fn(Vec<CalendarDate>)>,
    motion: Motion,
    grid_node: ElementRef,
}
impl Calendar {
    fn clamp_date(&self, d: CalendarDate) -> CalendarDate {
        let (min, max) = self.range.bounds();
        bounded(d).clamp(min, max)
    }
    fn clamp_page(&self, page: Page) -> Page {
        Page {
            date: self.clamp_date(page.date),
            ..page
        }
    }
    fn overlaps(&self, d: CalendarDate, mode: Mode, cal: &Locale) -> bool {
        let (min, max) = self.range.bounds();
        let (start, end) = match mode {
            Mode::Month => (d, d),
            Mode::Year => {
                let start = cal.month_start(d);
                (
                    start,
                    cal.shift_months(start, 1).pred_opt().unwrap_or(start),
                )
            }
            Mode::Decade => {
                let start = cal.year_start(d);
                (start, cal.shift_years(start, 1).pred_opt().unwrap_or(start))
            }
        };
        end >= min && start <= max
    }
    fn navigate(&self, next: Page) {
        let old = self.page.get_untracked();
        let next = self.clamp_page(next);
        if old == next || self.settings.disabled.get_untracked() {
            return;
        }
        self.page.set(next);
        let cal = self.locale.get_untracked().0;
        if old.mode != next.mode
            || cal.is_native(old.date) != cal.is_native(next.date)
            || old.item(0, &cal) != next.item(0, &cal)
        {
            self.motion
                .play(old, next, &cal, self.theme.reduced_motion())
        }
    }
    fn activate(&self, d: CalendarDate) {
        if self.settings.disabled.get_untracked() || bounded(d) != d {
            return;
        }
        let page = self.page.get_untracked();
        let cal = self.locale.get_untracked().0;
        if !self.overlaps(d, page.mode, &cal) {
            return;
        }
        self.navigate(page.down(d, &cal));
        if page.mode == Mode::Month
            && let Some(values) = proposal(
                self.settings.selection_mode.get_untracked(),
                self.selected.get_untracked(),
                d,
            )
        {
            (self.change)(values)
        }
    }
    fn key(&self, e: &KeyEvent) {
        let page = self.page.get_untracked();
        if e.modifiers.alt || e.modifiers.cmd {
            return;
        }
        if e.modifiers.ctrl {
            match e.key.as_ref() {
                "ArrowUp" => self.navigate(page.up()),
                "ArrowDown" if page.mode != Mode::Month => self.activate(page.date),
                _ => {}
            }
            return;
        }
        let cal = self.locale.get_untracked().0;
        let width = if page.mode == Mode::Month { 7 } else { 4 };
        let n = match e.key.as_ref() {
            "PageUp" => return self.navigate(page.step(-1, &cal)),
            "PageDown" => return self.navigate(page.step(1, &cal)),
            "ArrowLeft" => -1,
            "ArrowRight" => 1,
            "ArrowUp" => -width,
            "ArrowDown" => width,
            _ if interaction::activation_key(e).is_some() && !e.repeat => {
                return self.activate(page.date);
            }
            _ => return,
        };
        let date = match page.mode {
            Mode::Month => bounded(page.date + chrono::Duration::days(n.into())),
            Mode::Year => bounded(cal.shift_months(page.date, n)),
            Mode::Decade => bounded(cal.shift_years(page.date, n)),
        };
        self.navigate(Page { date, ..page });
    }
    fn grid(self: &Rc<Self>) -> nsh_core::element::View {
        let page = self.page.get();
        let settings = self.settings;
        let p = self.theme.palette();
        let lang = settings.language.get();
        let cal = self.locale.get().0;
        let days = page.mode == Mode::Month;
        let mut body = view().flex_col().items_center();
        if days {
            let names = cal.weekdays();
            body = body.child(view().flex_row().h(px(44.)).children(names.map(|name| {
                view().w(px(40.)).items_center().justify_center().child(
                    text(name)
                        .text_size(px(12.))
                        .font_weight(if lang == CalendarLanguage::English {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(p.ink),
                )
            })));
        }
        let (rows, cols) = if days { (6, 7) } else { (4, 4) };
        // Lay out the union of the two viewports once. Overlapping weeks
        // are the same row, not two copies sliding past each other.
        let (before, after) = self.motion.extra.get();
        let first = -before;
        let h = page.row_height();
        let mut strip = view()
            .absolute()
            .top(px(first as f32 * h))
            .bind_translate_y(&self.motion.y);
        for row in first..rows + after {
            let mut line =
                view()
                    .flex_row()
                    .h(px(h))
                    .flex_shrink_0()
                    .when(!(0..rows).contains(&row), |v| {
                        v.pointer_events(PointerEvents::None)
                            .accessibility_elements_hidden(true)
                    });
            for col in 0..cols {
                let d = page.item(row * cols + col, &cal);
                let w = if days { 40. } else { 70. };
                let slot = view().w(px(w)).h(px(h)).items_center().justify_center();
                if d != bounded(d) {
                    line = line.child(slot);
                    continue;
                }
                let parts = cal.parts(d);
                let label = match page.mode {
                    Mode::Month => parts.day_label.clone(),
                    Mode::Year => parts.month_label.clone(),
                    Mode::Decade => parts.year_label.clone(),
                };
                let name = if days { d.to_string() } else { label.clone() };
                let outside = match page.mode {
                    Mode::Month => cal.month_start(d) != cal.month_start(page.date),
                    Mode::Year => parts.year != cal.parts(page.date).year,
                    Mode::Decade => {
                        !(page.decade(&cal)..page.decade(&cal) + 10).contains(&parts.year)
                    }
                };
                let today = Page {
                    date: settings.today,
                    mode: page.mode,
                }
                .matches(d, &cal);
                let selected = self.selected;
                let on = computed(move || {
                    days && settings.selection_mode.get() != CalendarSelectionMode::None
                        && selected.get().contains(&d)
                });
                let this = self.clone();
                let range_cal = cal.clone();
                let range_this = this.clone();
                let in_range = computed(move || range_this.overlaps(d, page.mode, &range_cal));
                let off = computed(move || settings.disabled.get() || !in_range.get());
                let mut cell = view()
                    .size(px(if days { 38. } else { 52. }))
                    .group_named("calendar-cell")
                    .items_center()
                    .justify_center()
                    .rounded(px(if days { 19. } else { 26. }))
                    .border(px(if today { 0. } else { 1. }))
                    .border_color(move || {
                        if !today && on.get() {
                            p.accent_fill
                        } else {
                            CLEAR
                        }
                    })
                    .role(AccessibilityRole::Button)
                    .label(SharedString::from(name))
                    .disabled(move || off.get())
                    .accessibility_state(move || AccessibilityState {
                        selected: on.get(),
                        disabled: off.get(),
                        ..Default::default()
                    })
                    .bg(move || {
                        if !today || on.get() {
                            CLEAR
                        } else if off.get() {
                            p.accent_fill_disabled
                        } else {
                            p.accent_fill
                        }
                    })
                    .hover(move |s| {
                        s.bg(move || {
                            if !today {
                                p.subtle_fill_hover
                            } else if on.get() {
                                CLEAR
                            } else {
                                p.accent_fill_hover
                            }
                        })
                        .border_color(move || {
                            if on.get() && !today {
                                p.accent_fill_hover
                            } else {
                                CLEAR
                            }
                        })
                    })
                    .active(move |s| {
                        s.bg(move || {
                            if !today {
                                p.subtle_fill_pressed
                            } else if on.get() {
                                CLEAR
                            } else {
                                p.accent_fill_pressed
                            }
                        })
                    })
                    .focusable(false)
                    .on_press(move |_: &()| {
                        this.grid_node.focus();
                        this.activate(d)
                    })
                    // Independent layout rounding of nested views shifts their centers
                    // at fractional DPI. Rasterize all three radii in one coordinate space.
                    .when(today && days, |cell| {
                        cell.child(
                            canvas(move || {
                                if !on.get() {
                                    return Painter::new();
                                }
                                let accent = if off.get() {
                                    p.accent_fill_disabled
                                } else {
                                    p.accent_fill
                                };
                                let circle = |p: Painter, r: f32| {
                                    p.begin_path().arc(19., 19., r, 0., std::f32::consts::TAU)
                                };
                                let outer =
                                    circle(Painter::new(), 19.).fill_color(color(accent)).fill();
                                let ring = circle(outer, 18.).fill_color(color(p.on_accent)).fill();
                                circle(ring, 16.)
                                    .fill_style_from_view(nsh_core::SvgPaint::CurrentColor)
                                    .fill()
                            })
                            .absolute()
                            .inset_0()
                            .pointer_events(PointerEvents::None)
                            .text_color(move || {
                                if off.get() {
                                    p.accent_fill_disabled
                                } else {
                                    p.accent_fill
                                }
                            })
                            .group_hover_named("calendar-cell", move |s| {
                                s.text_color(p.accent_fill_hover)
                            })
                            .group_active_named("calendar-cell", move |s| {
                                s.text_color(p.accent_fill_pressed)
                            }),
                        )
                    })
                    .child(
                        text(SharedString::from(label))
                            .text_size(px(14.))
                            .text_color(move || {
                                if off.get() {
                                    p.disabled_text
                                } else if today {
                                    p.on_accent
                                } else if outside && settings.out_of_scope.get() {
                                    p.muted
                                } else {
                                    p.ink
                                }
                            }),
                    );
                // Keep keyboard focus outside the selected item's 1 DIP stroke.
                if page.matches(d, &cal) {
                    cell = cell.child(
                        view()
                            .absolute()
                            .inset(px(if today { -1. } else { -2. }))
                            .rounded(px(28.))
                            .border(px(1.))
                            .border_color(CLEAR)
                            .group_focus_visible_named("calendar-grid", move |s| {
                                s.border_color(p.focus)
                            })
                            .group_hover_named("calendar-cell", |s| s.border_color(CLEAR))
                            .pointer_events(PointerEvents::None),
                    );
                }
                if settings.group_labels.get()
                    && ((days && parts.day == 1)
                        || (page.mode == Mode::Year && d == cal.year_start(d)))
                {
                    cell = cell.child(
                        text(SharedString::from(if days {
                            parts.month_label.clone()
                        } else {
                            parts.year_label.clone()
                        }))
                        .absolute()
                        .top(px(if days { 0. } else { 6. }))
                        .text_size(px(8.))
                        .text_color(if today {
                            p.on_accent
                        } else {
                            p.muted
                        }),
                    );
                }
                line = line.child(slot.child(cell));
            }
            strip = strip.child(line);
        }
        body.child(
            view()
                .relative()
                .w(px(280.))
                .h(px(rows as f32 * h))
                .overflow_hidden()
                .child(strip),
        )
    }
}

/// Build an inline calendar. Navigation is local, selection is caller-owned.
/// ```no_run
/// use fluent_nsh::controls::*;
/// use nsh_core::prelude::*;
/// let days = signal(Vec::<CalendarDate>::new());
/// let calendar = fluent_calendar_view(days, CalendarViewSettings::default(), move |v| days.set(v));
/// ```
pub fn fluent_calendar_view(
    selected: impl Into<Prop<Vec<CalendarDate>>>,
    settings: CalendarViewSettings,
    change: impl Fn(Vec<CalendarDate>) + 'static,
) -> impl IntoElement {
    fluent_calendar_view_with(
        selected,
        settings,
        CalendarViewRange::default(),
        None,
        true,
        change,
    )
}

pub(crate) fn fluent_calendar_view_with(
    selected: impl Into<Prop<Vec<CalendarDate>>>,
    settings: CalendarViewSettings,
    range: CalendarViewRange,
    grid_ref: Option<ElementRef>,
    framed: bool,
    change: impl Fn(Vec<CalendarDate>) + 'static,
) -> impl IntoElement {
    let theme = FluentTheme::current();
    let p = theme.palette();
    let motion = Motion::new();
    let initial = bounded(settings.display_date.unwrap_or(settings.today));
    let (min, max) = range.bounds();
    let page = signal(Page {
        date: initial.clamp(min, max),
        mode: Mode::Month,
    });
    let locale = computed(move || {
        DisplayCalendar(Rc::new(Locale::new(
            settings.language.get(),
            settings.identifier.get(),
        )))
    });
    let calendar = Rc::new(Calendar {
        locale,
        theme,
        settings,
        range,
        page,
        selected: selected.into(),
        change: Box::new(change),
        motion,
        grid_node: grid_ref.unwrap_or_else(element_ref),
    });
    let title = computed(move || SharedString::from(page.get().title(&locale.get().0)));
    let heading = calendar.clone();
    let mut header = view()
        .flex_row()
        .items_center()
        .h(px(48.))
        .px(px(7.))
        .gap(px(6.))
        .border_b(px(1.))
        .border_color(p.border)
        .child(
            fluent_icon_button(
                title,
                ButtonAppearance::Subtle,
                computed(move || settings.disabled.get() || page.get().mode == Mode::Decade),
                move || heading.navigate(page.get_untracked().up()),
                view()
                    .pl(px(8.))
                    .bind_opacity(&motion.header)
                    .child(dynamic(move || {
                        let title = title.get();
                        let heading = text("")
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD);
                        if let Some((year, month)) =
                            title.strip_suffix('月').and_then(|s| s.split_once('年'))
                        {
                            heading
                                .child(year.to_owned())
                                .child(text("年").font_weight(FontWeight::NORMAL))
                                .child(month.to_owned())
                                .child(text("月").font_weight(FontWeight::NORMAL))
                        } else {
                            heading.child(title.to_string())
                        }
                    })),
            )
            .flex_row()
            .justify_start()
            .flex_1(),
        );
    for (n, name, glyph) in [(-1, "Previous", "caret_up"), (1, "Next", "caret_down")] {
        let markup = icon_variant(glyph, 12, IconStyle::Filled, None)
            .expect("bundled calendar caret")
            .svg_markup()
            .expect("valid caret SVG");
        let c = calendar.clone();
        let c_disabled = calendar.clone();
        header = header.child(
            fluent_icon_button(
                name,
                ButtonAppearance::Subtle,
                computed(move || {
                    settings.disabled.get() || {
                        let current = page.get();
                        let cal = locale.get().0;
                        let next = c_disabled.clamp_page(current.step(n, &cal));
                        next.item(0, &cal) == current.item(0, &cal)
                    }
                }),
                move || c.navigate(page.get_untracked().step(n, &locale.get_untracked().0)),
                svg(nsh_core::element::ImageSrc::svg_markup(&markup))
                    .size(px(16.))
                    .text_color(p.ink),
            )
            .w(px(32.))
            .h(px(34.)),
        );
    }
    let keys = calendar.clone();
    let capture = interaction::button_activation_keys()
        .chain(
            [
                Key::Left,
                Key::Right,
                Key::Up,
                Key::Down,
                Key::PageUp,
                Key::PageDown,
            ]
            .map(|key| Keystroke {
                key,
                modifiers: Modifiers::default(),
            }),
        )
        .chain([Key::Up, Key::Down].map(|key| Keystroke {
            key,
            modifiers: Modifiers {
                ctrl: true,
                ..Default::default()
            },
        }));
    let grid = view()
        .element_ref(&calendar.grid_node)
        .capture_keys(KeyCapture::keys(capture))
        .h(px(284.))
        .overflow_hidden()
        .focusable(move || !settings.disabled.get())
        .disabled(settings.disabled)
        .group_named("calendar-grid")
        .on_key_down(move |e: &KeyEvent| keys.key(e))
        .child(
            view()
                .bind_scale(&motion.scale)
                .bind_opacity(&motion.opacity)
                .child(dynamic(move || calendar.grid())),
        );
    let root = view().flex_col().w(px(286.)).flex_shrink(0.);
    if framed {
        root.rounded(px(4.))
            .border(px(1.))
            .border_color(p.border)
            .bg(p.surface)
            .child(header)
            .child(grid)
    } else {
        root.child(header).child(grid)
    }
}
