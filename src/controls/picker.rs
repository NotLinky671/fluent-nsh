//! Shared WinUI DatePicker / TimePicker parts: the 32 DIP field button, the
//! 398 DIP flyout presenter, the looping selector columns, and WinUI's
//! `PickerFlyoutThemeTransition` open clip motion.

use std::rc::Rc;

use nsh_core::{
    AccessibilityState, AccessibilityValue, ClipInset, KeyCapture, KeyEvent, MouseEvent,
    WheelEvent,
    element::{AnyElement, ImageSrc, svg, text as text_label},
    keymap::{Key, Keystroke, Modifiers},
    prelude::*,
};

use super::text_field::fluent_glyph;
use crate::{
    icons::{IconStyle, icon_variant},
    theme::{FluentTheme, Palette},
};

/// `DatePickerFlyoutPresenter` / `TimePickerFlyoutPresenter` height.
pub(super) const FLYOUT_HEIGHT: f32 = 398.0;
pub(super) const FLYOUT_RADIUS: f32 = 4.0;
pub(super) const FLYOUT_SHADOW_DEPTH: f32 = 32.0;
pub(super) const FLYOUT_MARGIN: f32 = 4.0;
/// WinUI positions the picker so the highlight row is centred on the 32 DIP
/// field: the flyout top sits 162.5 DIP above the field's top. NSH places a
/// `Top` overlay at `anchor.top - offset - height`, so the offset that lands
/// there is -235.5 DIP. Asking for `Top` also keeps a bottom-edge field from
/// flipping to a different formula: when the requested side lacks room, NSH
/// flips to the other side and clamps inside the safe area, matching WinUI's
/// final nudge back on screen instead of shifting the flyout 41 DIP.
pub(super) const FLYOUT_OFFSET: f32 = -194.5;
pub(super) const FLYOUT_TOP_OFFSET: f32 = -(FLYOUT_HEIGHT + FIELD_HEIGHT + FLYOUT_OFFSET);
/// The field centre is 20.5 DIP above the flyout centre.
pub(super) const OFFSET_FROM_CENTER: f32 = -20.5;
pub(super) const ACCEPT_ROW_HEIGHT: f32 = 41.0;
pub(super) const HIGHLIGHT_HEIGHT: f32 = 40.0;
pub(super) const HOST_HEIGHT: f32 = FLYOUT_HEIGHT - 2.0 - ACCEPT_ROW_HEIGHT;
pub(super) const HIGHLIGHT_TOP: f32 = (HOST_HEIGHT - HIGHLIGHT_HEIGHT) / 2.0;
pub(super) const ITEM_HEIGHT: f32 = 40.0;
pub(super) const FIELD_HEIGHT: f32 = 32.0;
pub(super) const FIELD_RADIUS: f32 = 4.0;
/// WinUI `PickerFlyoutThemeTransition` opening duration and closed ratio.
pub(super) const OPEN_MS: f32 = 250.0;
const OPEN_CLOSED_RATIO: f32 = 0.50;
const SELECT_MS: f32 = 180.0;
const SELECT_EASE: Easing = Easing::Bezier(0.0, 0.0, 0.0, 1.0);
/// A looping selector repeats its items in three copies so the selected item
/// can wrap through the seam while staying in the middle copy.
const LOOP_COPIES: i32 = 3;

const fn abs(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

const fn closed_clip_scale(offset: f32, length: f32, closed_ratio: f32) -> f32 {
    let clip_length = length * closed_ratio;
    let max_offset = length * (1.0 - closed_ratio) / 2.0;
    if abs(offset) > max_offset {
        let pixels_off = clip_length / 2.0 - (length / 2.0 - abs(offset));
        pixels_off / length * 2.0 + closed_ratio
    } else {
        closed_ratio
    }
}

const fn opened_clip_scale(offset: f32, length: f32) -> f32 {
    (0.5 + abs(offset) / length) * 2.0
}

#[cfg(test)]
pub(super) const OPEN_INITIAL_SCALE: f32 =
    closed_clip_scale(OFFSET_FROM_CENTER, FLYOUT_HEIGHT, OPEN_CLOSED_RATIO);
#[cfg(test)]
pub(super) const OPEN_FINAL_SCALE: f32 = opened_clip_scale(OFFSET_FROM_CENTER, FLYOUT_HEIGHT);
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PickerFrame {
    pub scale: f32,
    pub opacity: f32,
    pub clipped: bool,
    /// `OffsetFromCenter` in flyout coordinates: field centre minus flyout
    /// centre. WinUI computes it from the placed flyout, so clamping the
    /// flyout back on screen near a window edge moves the clip centre with
    /// the field; the default is the unclamped `-20.5` DIP.
    pub offset: f32,
}

impl PickerFrame {
    #[cfg(test)]
    pub const OPEN_START: Self = Self::open_start(OFFSET_FROM_CENTER);
    pub const OPEN_END: Self = Self::open_end(OFFSET_FROM_CENTER);

    pub(super) const fn open_start(offset: f32) -> Self {
        Self {
            scale: closed_clip_scale(offset, FLYOUT_HEIGHT, OPEN_CLOSED_RATIO),
            opacity: 1.0,
            clipped: true,
            offset,
        }
    }
    pub(super) const fn open_end(offset: f32) -> Self {
        Self {
            scale: opened_clip_scale(offset, FLYOUT_HEIGHT),
            opacity: 1.0,
            clipped: false,
            offset,
        }
    }

    /// The vertical clip rectangle in flyout coordinates. WinUI keeps the
    /// clip centred on the field centre (`offsetFromCenter`) and scales the
    /// flyout height about it.
    pub(super) fn clip(&self) -> ClipInset {
        let half = FLYOUT_HEIGHT * self.scale / 2.0;
        let top = FLYOUT_HEIGHT / 2.0 + self.offset - half;
        let bottom = FLYOUT_HEIGHT / 2.0 - self.offset - half;
        ClipInset::new()
            .top(px(top))
            .bottom(px(bottom))
            .rounded(px(FLYOUT_RADIUS))
    }
}

/// WinUI's `cubic-bezier(0,0,0,1)` solved for time: `x = t³`, then
/// `y = 3t² − 2t³`.
pub(super) fn ease_split(progress: f32) -> f32 {
    let p = progress.clamp(0.0, 1.0);
    let t = p.cbrt();
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn frame_at_open(from_scale: f32, elapsed_ms: f32, offset: f32) -> PickerFrame {
    let final_scale = opened_clip_scale(offset, FLYOUT_HEIGHT);
    if elapsed_ms >= OPEN_MS {
        return PickerFrame::open_end(offset);
    }
    let progress = ease_split(elapsed_ms / OPEN_MS);
    PickerFrame {
        scale: from_scale + (final_scale - from_scale) * progress,
        opacity: 1.0,
        clipped: true,
        offset,
    }
}

#[derive(Clone, Copy)]
pub(super) struct PickerMotion {
    frame: Signal<PickerFrame>,
    offset: Stored<f32>,
    task: Stored<Option<Spawned<()>>>,
    owner: Owner,
    generation: Signal<u64>,
}

impl PickerMotion {
    pub(super) fn new() -> Self {
        Self {
            frame: signal(PickerFrame::OPEN_END),
            offset: stored(OFFSET_FROM_CENTER),
            task: stored(None),
            owner: Owner::current(),
            generation: signal(0),
        }
    }

    pub(super) fn frame(&self) -> Signal<PickerFrame> {
        self.frame
    }

    pub(super) fn offset(&self) -> f32 {
        self.offset.get()
    }

    /// Updates `OffsetFromCenter` from the placed flyout. Called before the
    /// open transition starts and whenever the flyout is re-placed, so a
    /// flyout clamped back on screen still clips around the field centre.
    pub(super) fn set_offset(&self, offset: f32) {
        if (self.offset.get() - offset).abs() > 0.01 {
            self.offset.replace(offset);
            let current = self.frame.get_untracked();
            self.frame.set(PickerFrame { offset, ..current });
        }
    }

    pub(super) fn snap(&self, frame: PickerFrame) {
        self.cancel();
        self.frame.set(frame);
    }

    fn bump(&self) -> u64 {
        let id = self.generation.get_untracked().wrapping_add(1);
        self.generation.set(id);
        id
    }

    pub(super) fn cancel(&self) {
        if let Some(task) = self.task.replace(None) {
            task.cancel();
        }
        self.bump();
    }

    pub(super) fn open(&self, from: PickerFrame, offset: f32) {
        self.cancel();
        self.set_offset(offset);
        let id = self.bump();
        let final_scale = opened_clip_scale(offset, FLYOUT_HEIGHT);
        let minimum = closed_clip_scale(offset, FLYOUT_HEIGHT, OPEN_CLOSED_RATIO);
        let from_scale = from.scale.clamp(minimum, final_scale);
        if from_scale >= final_scale {
            self.frame.set(PickerFrame::open_end(offset));
            return;
        }
        self.frame.set(PickerFrame {
            scale: from_scale,
            opacity: 1.0,
            clipped: true,
            offset,
        });
        let motion = *self;
        let task = self.owner.run(|| {
            spawn(async move {
                let start = next_frame().await;
                loop {
                    let now = next_frame().await;
                    if motion.generation.get_untracked() != id {
                        break;
                    }
                    let elapsed = (now - start).as_secs_f32() * 1_000.0;
                    let offset = motion.offset.get();
                    motion.frame.set(frame_at_open(from_scale, elapsed, offset));
                    if elapsed >= OPEN_MS {
                        break;
                    }
                }
            })
        });
        self.task.replace(Some(task));
    }
}

/// The field header + 32 DIP trigger, shared by DatePicker and TimePicker.
#[allow(clippy::too_many_arguments)]
pub(super) fn picker_field<C>(
    p: Palette,
    header: Prop<Option<SharedString>>,
    disabled: Prop<bool>,
    is_open: Memo<bool>,
    change_open: impl Fn(bool) + Copy + 'static,
    value_text: Prop<SharedString>,
    field_anchor: ElementRef,
    field_width: Signal<f32>,
    hovered: Signal<bool>,
    pressed: Signal<bool>,
    min_width: f32,
    content: C,
) -> impl IntoElement
where
    C: IntoElement + 'static,
{
    effect(move || {
        if disabled.get() {
            hovered.set(false);
            pressed.set(false);
        }
    });
    let header_row = when(
        move || header.get().is_some(),
        move || {
            text(move || header.get().unwrap_or_default())
                .mb(px(4.0))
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
    let trigger_button = {
        let toggle = change_open;
        let open = is_open;
        nsh_base::button()
            .element_ref(&field_anchor)
            .accessibility_label(header)
            .disabled(disabled)
            .expanded(expanded)
            .has_popup(true)
            .accessibility_value(move || {
                Some(AccessibilityValue {
                    text: Some(value_text.get().as_str().into()),
                    ..AccessibilityValue::default()
                })
            })
            .relative()
            .group()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .h(px(FIELD_HEIGHT))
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
            .on_layout(move |bounds: &Bounds<Points>| {
                let width = bounds.size.width.0;
                if (field_width.get_untracked() - width).abs() > 0.5 {
                    field_width.set(width);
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
                    toggle(!open.get_untracked());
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
                view()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_grow(1.0)
                    .min_w(px(0.0))
                    .h_full()
                    .child(content),
            )
    };
    let trigger_keys = {
        let toggle = change_open;
        let open = is_open;
        view()
            .capture_keys(KeyCapture::keys([
                Keystroke {
                    key: Key::Up,
                    modifiers: Modifiers {
                        alt: true,
                        ..Modifiers::default()
                    },
                },
                Keystroke {
                    key: Key::Down,
                    modifiers: Modifiers {
                        alt: true,
                        ..Modifiers::default()
                    },
                },
            ]))
            .on_key_down(move |event: &KeyEvent| {
                if event.default_prevented
                    && !event.repeat
                    && event.modifiers.alt
                    && matches!(event.key.as_str(), "ArrowUp" | "ArrowDown")
                {
                    toggle(!open.get_untracked());
                }
            })
            .child(trigger_button)
    };

    view()
        .flex_col()
        .w_full()
        .min_w(px(min_width))
        .max_w(px(456.0))
        .child(header_row)
        .child(trigger_keys)
}

fn icon_svg(name: &str, size: f32, color: impl IntoReactive<AdaptiveColor>) -> AnyElement {
    match fluent_glyph(name) {
        Some(image) => svg(image).size(px(size)).text_color(color).into_element(),
        None => text_label("•")
            .text_size(px(size))
            .text_color(color)
            .into_element(),
    }
}

fn flyout_button(
    p: Palette,
    label: &'static str,
    glyph: &'static str,
    left_margin: f32,
    right_margin: f32,
    action: Rc<dyn Fn()>,
) -> AnyElement {
    let hovered = signal(false);
    let pressed = signal(false);
    let foreground = move || {
        if p.high_contrast {
            if pressed.get() || hovered.get() {
                p.action
            } else {
                p.ink
            }
        } else {
            p.ink
        }
    };
    nsh_base::button()
        .accessibility_label(label)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
        })
        .on_press_down(move || pressed.set(true))
        .on_press_up(move || pressed.set(false))
        .on_press(move || action())
        .relative()
        .group()
        .flex()
        .items_center()
        .justify_center()
        .flex_grow(1.0)
        .min_w(px(0.0))
        .h(px(33.0))
        .ml(px(left_margin))
        .mr(px(right_margin))
        .rounded(px(4.0))
        .border(px(if p.high_contrast { 1.0 } else { 0.0 }))
        .border_color(if p.high_contrast { p.ink } else { p.border })
        .bg(move || {
            if p.high_contrast {
                if pressed.get() {
                    p.surface
                } else if hovered.get() {
                    p.action_text
                } else {
                    p.surface
                }
            } else if pressed.get() {
                p.subtle_fill_pressed
            } else if hovered.get() {
                p.subtle_fill_hover
            } else {
                AdaptiveColor::TRANSPARENT
            }
        })
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .rounded(px(4.0))
                .border(px(2.0))
                .border_color(p.focus)
                .opacity(0.0)
                .app_class("group-focus-visible:opacity-100")
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .child(icon_svg(glyph, 16.0, foreground))
        .into_element()
}

/// The shared flyout presenter: 398 DIP tall, 4 DIP radius, 1 DIP border,
/// acrylic surface approximated by `surface`, WinUI highlight row and the
/// accept/dismiss row. The outer view owns the elevation shadow and group
/// opacity; the inner view is clipped by the PickerFlyoutThemeTransition.
#[allow(clippy::too_many_arguments)]
pub(super) fn picker_presenter(
    p: Palette,
    frame: Signal<PickerFrame>,
    width: Prop<f32>,
    content: impl IntoElement + 'static,
    on_accept: Rc<dyn Fn()>,
    on_dismiss: Rc<dyn Fn()>,
    accept_margin: (f32, f32),
    dismiss_margin: (f32, f32),
    flyout_ref: ElementRef,
) -> impl IntoElement {
    let accept = flyout_button(
        p,
        "Accept",
        "checkmark",
        accept_margin.0,
        accept_margin.1,
        on_accept,
    );
    let dismiss = flyout_button(
        p,
        "Dismiss",
        "dismiss",
        dismiss_margin.0,
        dismiss_margin.1,
        on_dismiss,
    );
    let highlight_color = if p.high_contrast {
        p.action
    } else {
        p.accent_fill
    };
    view()
        .relative()
        .element_ref(&flyout_ref)
        .style_with(move |s| {
            let frame = frame.get();
            let s = s
                .w(px(width.get()))
                .h(px(FLYOUT_HEIGHT))
                .opacity(frame.opacity);
            p.theme_shadow_with_opacity(s, FLYOUT_SHADOW_DEPTH, frame.opacity)
        })
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .flex_col()
                .rounded(px(FLYOUT_RADIUS))
                .border(px(1.0))
                .border_color(if p.high_contrast { p.ink } else { p.border })
                .bg(p.surface)
                .overflow_hidden()
                .style_with(move |s| {
                    let frame = frame.get();
                    if frame.clipped {
                        s.clip_path(frame.clip())
                    } else {
                        s
                    }
                })
                .child(
                    view()
                        .relative()
                        .flex_grow(1.0)
                        .min_h(px(0.0))
                        .w_full()
                        .overflow_hidden()
                        .child(
                            view()
                                .absolute()
                                .left(px(4.0))
                                .right(px(4.0))
                                .top(px(HIGHLIGHT_TOP))
                                .h(px(HIGHLIGHT_HEIGHT))
                                .rounded(px(FLYOUT_RADIUS))
                                .bg(highlight_color)
                                .pointer_events(PointerEvents::None)
                                .accessibility_elements_hidden(true),
                        )
                        .child(content),
                )
                .child(
                    view()
                        .relative()
                        .flex()
                        .flex_row()
                        .items_center()
                        .w_full()
                        .h(px(ACCEPT_ROW_HEIGHT))
                        .child(
                            view()
                                .absolute()
                                .left(px(0.0))
                                .right(px(0.0))
                                .top(px(0.0))
                                .h(px(1.0))
                                .bg(if p.high_contrast {
                                    p.ink
                                } else {
                                    p.section_border
                                })
                                .pointer_events(PointerEvents::None)
                                .accessibility_elements_hidden(true),
                        )
                        .child(accept)
                        .child(dismiss),
                ),
        )
}

/// The bundled Fluent caret SVGs CalendarView uses for its previous/next
/// arrows: 12 px Filled on a 16 DIP canvas.
fn selector_caret_markup(glyph: &str) -> String {
    icon_variant(glyph, 12, IconStyle::Filled, None)
        .expect("bundled picker caret")
        .svg_markup()
        .expect("valid caret SVG")
}

fn selector_glyph(
    p: Palette,
    glyph: &'static str,
    hovered: Signal<bool>,
    pressed: Signal<bool>,
) -> AnyElement {
    let markup = selector_caret_markup(glyph);
    svg(ImageSrc::svg_markup(&markup))
        .size(px(16.0))
        .text_color(move || {
            let hovered = hovered.get();
            let pressed = pressed.get();
            if p.high_contrast {
                if hovered || pressed { p.action } else { p.ink }
            } else if hovered || pressed {
                p.ink
            } else {
                p.muted
            }
        })
        .into_element()
}

fn nav_button(
    p: Palette,
    glyph: &'static str,
    on_step: Rc<dyn Fn(i32)>,
    delta: i32,
    top: bool,
    nav_over: Signal<bool>,
) -> AnyElement {
    let hovered = signal(false);
    let pressed = signal(false);
    let mut button = nsh_base::button()
        .accessibility_label(if delta < 0 { "Previous" } else { "Next" })
        .on_mouse_enter(move |_: &MouseEvent| {
            hovered.set(true);
            nav_over.set(true);
        })
        .on_mouse_leave(move |_: &MouseEvent| {
            hovered.set(false);
            pressed.set(false);
            nav_over.set(false);
        })
        .on_press_down(move || pressed.set(true))
        .on_press_up(move || pressed.set(false))
        .on_press(move || on_step(delta))
        .absolute()
        .left(px(0.0))
        .right(px(0.0))
        .flex()
        .items_center()
        .justify_center()
        .w_full()
        .h(px(34.0))
        // The button surface is always opaque so the rows behind it never
        // show through. WinUI layers the subtle hover/pressed fill over an
        // opaque acrylic background instead of making the button transparent.
        .bg(p.surface)
        .scale(move || if pressed.get() { 0.875_f32 } else { 1.0_f32 })
        .origin_center()
        .child(
            view()
                .absolute()
                .inset(px(0.0))
                .bg(move || {
                    if p.high_contrast {
                        if hovered.get() && !pressed.get() {
                            p.action_text
                        } else {
                            AdaptiveColor::TRANSPARENT
                        }
                    } else if pressed.get() {
                        p.subtle_fill_pressed
                    } else if hovered.get() {
                        p.subtle_fill_hover
                    } else {
                        AdaptiveColor::TRANSPARENT
                    }
                })
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .child(selector_glyph(p, glyph, hovered, pressed));
    button = if top {
        button.top(px(0.0))
    } else {
        button.bottom(px(0.0))
    };
    button.into_element()
}

/// One WinUI LoopingSelector column: a 40 DIP pitch list, selected row
/// centred in the 355 DIP host, up/down RepeatButtons on pointer-over,
/// wheel, tap, drag and keyboard navigation. Selection changes scroll with
/// WinUI's animated snap (180 ms, `cubic-bezier(0,0,0,1)`, matching the
/// measured DManip one-item scroll) and honour reduced
/// motion. Tapping/keys commit through the parent; Enter/Space/Alt+Up/Down
/// accept the flyout.
#[allow(clippy::too_many_arguments)]
pub(super) fn looping_selector(
    p: Palette,
    theme: FluentTheme,
    label: SharedString,
    items: Prop<Vec<SharedString>>,
    selected: Prop<usize>,
    looping: bool,
    align_left: bool,
    on_change: Rc<dyn Fn(usize)>,
    on_accept: Rc<dyn Fn()>,
    column_ref: ElementRef,
    prev_focus: Option<ElementRef>,
    next_focus: Option<ElementRef>,
) -> impl IntoElement {
    let offset = animated_value(0.0);
    let copies = if looping { LOOP_COPIES } else { 1 };
    let center_copy = if looping { 1 } else { 0 };
    let initial_len = items.get_untracked().len();
    let initial_sel = selected.get_untracked().min(initial_len.saturating_sub(1));
    let initial_visual = if initial_len == 0 {
        0
    } else {
        center_copy * initial_len as i32 + initial_sel as i32
    };
    let visual = signal(initial_visual);
    let last_len = signal(initial_len);
    let last_selected = signal(initial_sel);
    let stepping = signal(false);
    let step_generation = signal(0_u64);
    let nav_over = signal(false);
    offset.set(HIGHLIGHT_TOP - initial_visual as f32 * ITEM_HEIGHT);

    effect(move || {
        let list = items.get();
        let len = list.len();
        let prev_len = last_len.get_untracked();
        let prev_sel = last_selected.get_untracked();
        if len == 0 {
            visual.set(0);
            last_len.set(0);
            last_selected.set(0);
            offset.stop();
            offset.set(HIGHLIGHT_TOP);
            stepping.set(false);
            step_generation.set(step_generation.get_untracked().wrapping_add(1));
            return;
        }
        let sel = selected.get().min(len - 1);
        if len != prev_len {
            let v = center_copy * len as i32 + sel as i32;
            visual.set(v);
            offset.stop();
            offset.set(HIGHLIGHT_TOP - v as f32 * ITEM_HEIGHT);
            last_len.set(len);
            last_selected.set(sel);
            stepping.set(false);
            step_generation.set(step_generation.get_untracked().wrapping_add(1));
            return;
        }
        if sel == prev_sel {
            last_len.set(len);
            return;
        }
        let mut delta = sel as i32 - prev_sel as i32;
        if looping && len > 0 {
            let half = len as i32 / 2;
            if delta > half {
                delta -= len as i32;
            } else if delta < -half {
                delta += len as i32;
            }
        }
        let mut v = visual.get_untracked() + delta;
        if looping {
            let total = copies * len as i32;
            if v < 0 || v >= total {
                // Rare: several steps landed before the previous animation
                // finished. Settle in one commit on a rendered copy so the
                // next step keeps the same visual position.
                let settled = center_copy * len as i32 + v.rem_euclid(len as i32);
                visual.set(settled);
                offset.stop();
                offset.set(HIGHLIGHT_TOP - settled as f32 * ITEM_HEIGHT);
                stepping.set(false);
                step_generation.set(step_generation.get_untracked().wrapping_add(1));
                last_len.set(len);
                last_selected.set(sel);
                return;
            }
        } else {
            v = v.clamp(0, len as i32 - 1);
        }
        let target = HIGHLIGHT_TOP - v as f32 * ITEM_HEIGHT;
        offset.stop();
        let generation = step_generation.get_untracked().wrapping_add(1);
        step_generation.set(generation);
        if delta.abs() > 6 || untracked(|| theme.reduced_motion()) {
            let settled = if looping {
                center_copy * len as i32 + v.rem_euclid(len as i32)
            } else {
                v
            };
            visual.set(settled);
            offset.set(HIGHLIGHT_TOP - settled as f32 * ITEM_HEIGHT);
            stepping.set(false);
        } else {
            // Wrap steps animate into the adjacent copy; recentering to the
            // identical centre copy happens after the motion so the wrap does
            // not skip its 180 ms scroll.
            visual.set(v);
            // Suppress row hover while the column scrolls under a stationary
            // pointer so no transient hover highlight flashes during a step.
            stepping.set(true);
            let end = offset.timing(target, SELECT_MS, SELECT_EASE);
            spawn(async move {
                if end.await && step_generation.get_untracked() == generation {
                    if looping {
                        let settled = center_copy * len as i32 + v.rem_euclid(len as i32);
                        if settled != v {
                            visual.set(settled);
                            offset.set(HIGHLIGHT_TOP - settled as f32 * ITEM_HEIGHT);
                        }
                    }
                    stepping.set(false);
                }
            });
        }
        last_len.set(len);
        last_selected.set(sel);
    });

    let step: Rc<dyn Fn(i32)> = {
        let on_change = Rc::clone(&on_change);
        Rc::new(move |delta: i32| {
            let list = items.get_untracked();
            let len = list.len();
            if len == 0 {
                return;
            }
            let cur = selected.get_untracked().min(len - 1) as i32;
            let next = if looping {
                (cur + delta).rem_euclid(len as i32)
            } else {
                (cur + delta).clamp(0, len as i32 - 1)
            };
            if next != cur {
                on_change(next as usize);
            }
        })
    };

    let key_capture: Vec<Keystroke> = [
        Key::Up,
        Key::Down,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Enter,
        Key::Char(' '),
    ]
    .into_iter()
    .flat_map(|key| {
        let plain = Keystroke {
            key,
            modifiers: Modifiers::default(),
        };
        let alt = Keystroke {
            key,
            modifiers: Modifiers {
                alt: true,
                ..Modifiers::default()
            },
        };
        [plain, alt]
    })
    .collect();

    let hovered = signal(false);

    {
        let on_change_key = Rc::clone(&on_change);
        let on_accept_key = Rc::clone(&on_accept);
        let step_key = Rc::clone(&step);
        let step_wheel = Rc::clone(&step);
        let step_pan = Rc::clone(&step);
        let on_change_list = Rc::clone(&on_change);
        view()
            .element_ref(&column_ref)
            .relative()
            .w_full()
            .h_full()
            .overflow_hidden()
            .focusable(true)
            .role(AccessibilityRole::List)
            .label(label.clone())
            .capture_keys(KeyCapture::keys(key_capture))
            .on_key_down(move |event: &KeyEvent| {
                let key = event.key.as_str();
                if event.modifiers.alt {
                    if matches!(key, "ArrowUp" | "ArrowDown") {
                        on_accept_key();
                    }
                    return;
                }
                match key {
                    "ArrowUp" => step_key(-1),
                    "ArrowDown" => step_key(1),
                    "PageUp" => step_key(-4),
                    "PageDown" => step_key(4),
                    "Home" => {
                        let len = items.get_untracked().len();
                        if len > 0 {
                            on_change_key(0);
                        }
                    }
                    "End" => {
                        let len = items.get_untracked().len();
                        if len > 0 {
                            on_change_key(len - 1);
                        }
                    }
                    "ArrowLeft" => {
                        if let Some(target) = prev_focus {
                            target.focus();
                        }
                    }
                    "ArrowRight" => {
                        if let Some(target) = next_focus {
                            target.focus();
                        }
                    }
                    "Enter" | " " => on_accept_key(),
                    _ => {}
                }
            })
            .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
            .on_mouse_leave(move |_: &MouseEvent| {
                hovered.set(false);
                nav_over.set(false);
            })
            .on_mouse_move(move |event: &MouseEvent| {
                let y = event.position.y.0;
                let over = y < 34.0 || y > HOST_HEIGHT - 34.0;
                if nav_over.get_untracked() != over {
                    nav_over.set(over);
                }
            })
            .on_wheel(move |event: &WheelEvent| {
                let y = event.delta.points(Points(1.0)).y.0;
                if y < 0.0 {
                    step_wheel(-1);
                } else if y > 0.0 {
                    step_wheel(1);
                }
            })
            .on_pan_start(move |event: &PanEvent| {
                let _ = event;
            })
            .on_pan_end(move |event: &PanEvent| {
                if event.cancelled {
                    return;
                }
                let dy = event.translation.y.0;
                let steps = (dy / ITEM_HEIGHT).round() as i32;
                if steps != 0 {
                    step_pan(-steps);
                }
            })
            .child(
                view()
                    .absolute()
                    .left(px(0.0))
                    .right(px(0.0))
                    .top(px(0.0))
                    .flex_col()
                    .bind_translate_y(&offset)
                    .child(dynamic(move || {
                        let list = items.get();
                        let len = list.len();
                        if len == 0 {
                            return view().into_element();
                        }
                        let mut column = view().flex_col().w_full();
                        for copy in 0..copies {
                            for (logical, text) in list.iter().enumerate() {
                                let visual_index = copy * len as i32 + logical as i32;
                                let vi = visual_index;
                                let label = text.clone();
                                let text = text.clone();
                                let on_change = Rc::clone(&on_change_list);
                                let hover_class: SharedString = format!(
                                    "hover:bg-[{}] dark:hover:bg-[{}] active:bg-[{}] dark:active:bg-[{}]",
                                    p.subtle_fill_hover.light.to_hex(),
                                    p.subtle_fill_hover.dark.to_hex(),
                                    p.subtle_fill_pressed.light.to_hex(),
                                    p.subtle_fill_pressed.dark.to_hex(),
                                )
                                .into();
                                let mut row = view()
                                    .group()
                                    .flex()
                                    .items_center()
                                    .mx(px(4.0))
                                    .my(px(2.0))
                                    .h(px(36.0))
                                    .w_full()
                                    .rounded(px(4.0))
                                    .app_class(move || {
                                        if stepping.get() || nav_over.get() {
                                            None
                                        } else {
                                            Some(hover_class.clone())
                                        }
                                    })
                                    .style_with(move |s| {
                                        // The selected row's grey fill is only
                                        // shown once the column rests on the
                                        // highlight; while scrolling it would
                                        // travel through the list as a stray
                                        // hover-like block.
                                        if visual.get() == vi && !stepping.get() {
                                            if p.high_contrast {
                                                s.bg(p.action)
                                            } else {
                                                s.bg(p.subtle_fill_hover)
                                            }
                                        } else {
                                            s
                                        }
                                    });
                                row = if align_left {
                                    row.justify_start().pl(px(9.0))
                                } else {
                                    row.justify_center()
                                };
                                let row = row
                                    .role(AccessibilityRole::Option)
                                    .label(label)
                                    .accessibility_state(move || AccessibilityState {
                                        selected: visual.get() == vi,
                                        ..AccessibilityState::default()
                                    })
                                    .accessibility_elements_hidden(copy != center_copy)
                                    .on_press(move || on_change(logical))
                                    .child(
                                        text_label(text)
                                            .pt(px(3.0))
                                            .pb(px(6.0))
                                            .text_size(px(14.0))
                                            .line_height(px(20.0))
                                            .text_color(move || {
                                                if visual.get() == vi {
                                                    if p.high_contrast {
                                                        p.action_text
                                                    } else {
                                                        p.on_accent
                                                    }
                                                } else {
                                                    p.ink
                                                }
                                            })
                                            .accessibility_elements_hidden(true),
                                    );
                                column = column.child(row);
                            }
                        }
                        column.into_element()
                    })),
            )
            .child(when(
                move || hovered.get(),
                move || {
                    let step_up = Rc::clone(&step);
                    let step_down = Rc::clone(&step);
                    view()
                        .absolute()
                        .inset(px(0.0))
                        .pointer_events(PointerEvents::BoxNone)
                        .child(nav_button(
                            p,
                            "caret_up",
                            step_up,
                            -1,
                            true,
                            nav_over,
                        ))
                        .child(nav_button(
                            p,
                            "caret_down",
                            step_down,
                            1,
                            false,
                            nav_over,
                        ))
                },
            ))
    }
}

#[cfg(test)]
mod tests;
