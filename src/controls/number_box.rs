//! WinUI's `NumberBox`: a single-line numeric field with inline or flyout
//! spin buttons, expression evaluation, and the two validation modes.
//!
//! The caller owns the value. `change` proposes the next number and the
//! caller's `value` property is what the field shows, exactly like the other
//! controlled Fluent controls. `NaN` is WinUI's "no value": the field is
//! empty, both spin buttons are disabled, and clearing the text commits
//! `NaN`.
//!
//! The field keeps what WinUI keeps in its private text box: the uncommitted
//! text the user is typing stays a draft until Enter, focus loss or a spin
//! step validates it. A committed proposal is shown immediately and falls
//! back to the caller's value if the caller does not answer it.

use std::rc::Rc;

use nsh_core::element::after_render;
use nsh_core::element::{AnyElement, Style, input, text as text_label};
use nsh_core::keymap::When;
use nsh_core::prelude::*;
use nsh_core::{
    AccessibilityActionDef, AccessibilityValue, Gradient, GradientKind, PropertyValue, StyleDecl,
    StyleKey,
};

use crate::theme::{FluentTheme, Palette};

/// `NumberBoxMinWidth`.
const MIN_WIDTH: f32 = 120.0;
/// `TextControlThemeMinHeight`: the field's height.
const FIELD_HEIGHT: f32 = 32.0;
/// `ControlCornerRadius`.
const FIELD_RADIUS: f32 = 4.0;
const FIELD_BORDER: f32 = 1.0;
/// `TextBoxTopHeaderMargin`'s bottom edge.
const HEADER_GAP: f32 = 8.0;
/// `OverlayCornerRadius`.
const POPUP_RADIUS: f32 = 8.0;
/// `TextControlElevationBorderBrush`: the strong bottom stop is reached 1 DIP
/// above the bottom edge and fades to the soft stop 2 DIP above it.
const FIELD_GRADIENT_FADE: f32 = 1.0;
/// The radial mask of a corner disc: the 1 DIP stroke spans radius 3..4 DIP of
/// the 4 DIP corner radius. The inner edge gets a 0.1 DIP feather; the outer
/// edge is the quarter-disc clip itself. Fractions are of the farthest corner
/// (4√2 DIP) of the 8 DIP disc.
const FIELD_ARC_INNER: f32 = 3.0 / (FIELD_RADIUS * std::f32::consts::SQRT_2);
const FIELD_ARC_FEATHER: f32 = 3.1 / (FIELD_RADIUS * std::f32::consts::SQRT_2);
/// The popup grid's padding, from the template (`Padding="6"` on the root).
const POPUP_PADDING: f32 = 6.0;
/// `NumberBoxPopupSpinButtonStyle` Width/Height.
const POPUP_SPIN: f32 = 36.0;
/// `Margin="0,0,0,4"` on the upper popup button.
const POPUP_GAP: f32 = 4.0;
/// `NumberBoxPopupShadowDepth`.
const POPUP_SHADOW: f32 = 16.0;
/// `NumberBoxSpinButtonStyle` MinWidth, minus the 8 DIP of horizontal margin.
const INLINE_SPIN_WIDTH: f32 = 32.0;
/// The field's 32 DIP minus `Margin="4"` top and bottom.
const INLINE_SPIN_HEIGHT: f32 = 24.0;
const INLINE_SPIN_TOP: f32 = 4.0;
/// `SpinButtonsColumn.Width = 72` in the `SpinButtonsVisible` state: the
/// text stops before the upper button's 4 DIP left margin.
const INLINE_INSET: f32 = 72.0;
/// `NumberBoxPopupIndicatorMargin` right (8) plus its 12 DIP glyph.
const COMPACT_INSET: f32 = 20.0;
/// `TextControlThemePadding` right.
const TEXT_INSET: f32 = 6.0;
/// `TextControlThemePadding` left.
const TEXT_LEFT_INSET: f32 = 10.0;
const GLYPH_SIZE: f32 = 12.0;
const POPUP_GLYPH_SIZE: f32 = 16.0;
/// The inline buttons' local `FontSize="{TemplateBinding FontSize}"`: the
/// control's 14 DIP default, not the 12 DIP in `NumberBoxSpinButtonStyle`.
const INLINE_GLYPH_SIZE: f32 = 14.0;
const FIELD_GROUP: &str = "fluent-number-box-field";
const INLINE_UP_GROUP: &str = "fluent-number-box-inline-up";
const INLINE_DOWN_GROUP: &str = "fluent-number-box-inline-down";
const POPUP_UP_GROUP: &str = "fluent-number-box-popup-up";
const POPUP_DOWN_GROUP: &str = "fluent-number-box-popup-down";

/// The spin buttons' `BrushTransition` on `ContentPresenter.Background` in
/// WinUI's `DefaultRepeatButtonStyle` (`NumberBox` uses that style as is).
const SPIN_FILL_TRANSITION_MS: f32 = 83.0;

/// WinUI `NumberBox.SpinButtonPlacementMode`: where the two spin buttons are
/// shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NumberBoxSpinButtonPlacement {
    /// No buttons; the keyboard and the wheel still step.
    #[default]
    Hidden,
    /// A small indicator inside the field; the buttons open in a flyout
    /// below it while the field has focus.
    Compact,
    /// Two buttons at the right of the field, always visible.
    Inline,
}

/// WinUI `NumberBox.ValidationMode`: what the field does with text that does
/// not parse, or a number outside the bounds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NumberBoxValidationMode {
    /// Invalid text reverts to the last valid value's text. Out-of-range
    /// values are clamped to the nearest bound.
    #[default]
    InvalidInputOverwritten,
    /// The invalid text stays in the field and no value is written. The
    /// caller validates in `change`; the text is replaced on the next commit.
    Disabled,
}

/// WinUI `NumberBox`'s properties beyond the value and its header.
///
/// Every field is a [`Prop`], so bounds, step sizes and modes can follow a
/// signal.
#[derive(Clone, Copy, Debug)]
pub struct NumberBoxSettings {
    /// `PlaceholderText`: shown while the field has no value or its text is
    /// empty.
    pub placeholder: Prop<SharedString>,
    /// `Minimum`. Defaults to `-f64::MAX`.
    pub min: Prop<f64>,
    /// `Maximum`. Defaults to `f64::MAX`.
    pub max: Prop<f64>,
    /// `SmallChange`: what the up/down buttons, the arrow keys and the wheel
    /// move by. Defaults to 1.
    pub small_change: Prop<f64>,
    /// `LargeChange`: what PageUp and PageDown move by. Defaults to 10.
    pub large_change: Prop<f64>,
    /// `SpinButtonPlacementMode`. Defaults to [`NumberBoxSpinButtonPlacement::Hidden`].
    pub spin_button_placement: Prop<NumberBoxSpinButtonPlacement>,
    /// `IsWrapEnabled`: stepping past a bound jumps to the other one.
    pub wrap: Prop<bool>,
    /// `AcceptsExpression`: the text may be an arithmetic expression.
    pub accepts_expression: Prop<bool>,
    /// `ValidationMode`. Defaults to [`NumberBoxValidationMode::InvalidInputOverwritten`].
    pub validation_mode: Prop<NumberBoxValidationMode>,
    /// `IsEnabled`.
    pub disabled: Prop<bool>,
}

impl Default for NumberBoxSettings {
    fn default() -> Self {
        Self {
            placeholder: Prop::from(SharedString::from("")),
            min: Prop::from(-f64::MAX),
            max: Prop::from(f64::MAX),
            small_change: Prop::from(1.0),
            large_change: Prop::from(10.0),
            spin_button_placement: Prop::from(NumberBoxSpinButtonPlacement::Hidden),
            wrap: Prop::from(false),
            accepts_expression: Prop::from(false),
            validation_mode: Prop::from(NumberBoxValidationMode::InvalidInputOverwritten),
            disabled: Prop::from(false),
        }
    }
}

impl NumberBoxSettings {
    /// WinUI's defaults: no bounds beyond the largest finite number, steps of
    /// 1 and 10, no buttons, no wrapping, no expressions, invalid text
    /// overwritten, enabled.
    pub fn new() -> Self {
        Self::default()
    }

    /// `PlaceholderText`.
    pub fn placeholder(mut self, placeholder: impl Into<Prop<SharedString>>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// `Minimum`.
    pub fn min(mut self, min: impl Into<Prop<f64>>) -> Self {
        self.min = min.into();
        self
    }

    /// `Maximum`.
    pub fn max(mut self, max: impl Into<Prop<f64>>) -> Self {
        self.max = max.into();
        self
    }

    /// `Minimum` and `Maximum` together.
    pub fn range(self, min: impl Into<Prop<f64>>, max: impl Into<Prop<f64>>) -> Self {
        self.min(min).max(max)
    }

    /// `SmallChange`: buttons, arrow keys and the wheel.
    pub fn small_change(mut self, small_change: impl Into<Prop<f64>>) -> Self {
        self.small_change = small_change.into();
        self
    }

    /// `LargeChange`: PageUp and PageDown.
    pub fn large_change(mut self, large_change: impl Into<Prop<f64>>) -> Self {
        self.large_change = large_change.into();
        self
    }

    /// `SpinButtonPlacementMode`.
    pub fn spin_button_placement(
        mut self,
        placement: impl Into<Prop<NumberBoxSpinButtonPlacement>>,
    ) -> Self {
        self.spin_button_placement = placement.into();
        self
    }

    /// `SpinButtonPlacementMode="Inline"`: always-visible buttons at the right.
    pub fn inline_spin_buttons(self) -> Self {
        self.spin_button_placement(NumberBoxSpinButtonPlacement::Inline)
    }

    /// `SpinButtonPlacementMode="Compact"`: an indicator that opens the
    /// buttons in a flyout while the field is focused.
    pub fn compact_spin_buttons(self) -> Self {
        self.spin_button_placement(NumberBoxSpinButtonPlacement::Compact)
    }

    /// `IsWrapEnabled`.
    pub fn wrap(mut self, wrap: impl Into<Prop<bool>>) -> Self {
        self.wrap = wrap.into();
        self
    }

    /// `AcceptsExpression`.
    pub fn accepts_expression(mut self, accepts: impl Into<Prop<bool>>) -> Self {
        self.accepts_expression = accepts.into();
        self
    }

    /// `ValidationMode`.
    pub fn validation_mode(mut self, mode: impl Into<Prop<NumberBoxValidationMode>>) -> Self {
        self.validation_mode = mode.into();
        self
    }

    /// `IsEnabled`.
    pub fn disabled(mut self, disabled: impl Into<Prop<bool>>) -> Self {
        self.disabled = disabled.into();
        self
    }
}

/// One spin button's geometry and naming, from `NumberBox.xaml`.
#[derive(Clone, Copy)]
struct SpinSpec {
    group: &'static str,
    label: &'static str,
    /// `Content` in the template: a `SymbolThemeFontFamily` character.
    codepoint: &'static str,
    /// The Fluent System Icon used where that symbol font is not installed.
    glyph: &'static str,
    size: f32,
    /// Distance from the field's right edge; inline buttons only.
    right: f32,
    top: f32,
    width: f32,
    height: f32,
    inline: bool,
}

fn inline_up() -> SpinSpec {
    SpinSpec {
        group: INLINE_UP_GROUP,
        label: "Increase",
        codepoint: "\u{E70E}",
        glyph: "chevron_up",
        size: INLINE_GLYPH_SIZE,
        right: 40.0,
        top: INLINE_SPIN_TOP,
        width: INLINE_SPIN_WIDTH,
        height: INLINE_SPIN_HEIGHT,
        inline: true,
    }
}

fn inline_down() -> SpinSpec {
    SpinSpec {
        group: INLINE_DOWN_GROUP,
        label: "Decrease",
        codepoint: "\u{E70D}",
        glyph: "chevron_down",
        size: INLINE_GLYPH_SIZE,
        right: 4.0,
        top: INLINE_SPIN_TOP,
        width: INLINE_SPIN_WIDTH,
        height: INLINE_SPIN_HEIGHT,
        inline: true,
    }
}

fn popup_up() -> SpinSpec {
    SpinSpec {
        group: POPUP_UP_GROUP,
        label: "Increase",
        codepoint: "\u{E70E}",
        glyph: "chevron_up",
        size: POPUP_GLYPH_SIZE,
        right: 0.0,
        top: 0.0,
        width: POPUP_SPIN,
        height: POPUP_SPIN,
        inline: false,
    }
}

fn popup_down() -> SpinSpec {
    SpinSpec {
        group: POPUP_DOWN_GROUP,
        label: "Decrease",
        codepoint: "\u{E70D}",
        glyph: "chevron_down",
        size: POPUP_GLYPH_SIZE,
        right: 0.0,
        top: 0.0,
        width: POPUP_SPIN,
        height: POPUP_SPIN,
        inline: false,
    }
}

/// A WinUI `NumberBox`.
///
/// `header` is the label above the field (`None` or an empty string hides
/// it). `value` is the number the field shows; `f64::NAN` means no value.
/// `change` receives the next number when the user commits text, presses a
/// spin button or key, rolls the wheel over a focused field, or performs the
/// `increment`/`decrement` automation action. It is not called when the
/// result equals what is already shown (two `NaN`s count as equal).
///
/// Typing is not a commit: the draft is validated on Enter, on focus loss,
/// and before a spin step. With [`NumberBoxValidationMode::InvalidInputOverwritten`]
/// invalid text reverts and an out-of-range number is clamped; with
/// [`NumberBoxValidationMode::Disabled`] the text stays and the caller decides
/// what to do with `change`. Clearing the field commits `NaN`.
///
/// `accepts_expression` accepts WinUI's expression syntax: numbers, `+ - * / ^`
/// and parentheses, evaluated left to right by precedence (`^` binds tightest,
/// then `*` and `/`, then `+` and `-`). A leading minus belongs to the number
/// (`-3^2` is 9, `2*-3` is -6); there is no other unary operator. Division by
/// zero yields `NaN`, which clears the value like an empty field.
///
/// The control is styled after WinUI's `NumberBox.xaml` at commit
/// `144a053ce9cff0862b425a468cf5621a22bc598c`; see `docs/controls/number-box.md`
/// for the state table, the motion notes and the known deviations.
pub fn fluent_number_box(
    header: impl Into<Prop<Option<SharedString>>>,
    value: impl Into<Prop<f64>>,
    settings: NumberBoxSettings,
    change: impl Fn(f64) + 'static,
) -> View {
    let theme = FluentTheme::current();
    let p = theme.palette;
    let header = header.into();
    let value = value.into();
    let change = stored(Rc::new(change) as Rc<dyn Fn(f64)>);

    let pending = signal(None::<f64>);
    // The uncommitted text the user is editing. `None` shows the formatted
    // current value.
    let draft = signal(None::<String>);
    let focused = signal(false);
    let popup_open = signal(false);
    // Set while a pointer press is in flight on a popup spin button. Windows
    // moves focus before dispatching a pointer press, so a blur must not tear
    // the flyout down under that press.
    let popup_pressed = signal(false);
    let last = stored(value.get_untracked());
    let anchor = element_ref();
    let field_anchor = element_ref();

    let range = move || bounds(settings.min.get(), settings.max.get());
    // The value the field draws: the pending proposal until the caller
    // answers, then the caller's own, clamped as the validation mode says.
    let shown = move || {
        let raw = pending.get().unwrap_or_else(|| value.get());
        if settings.validation_mode.get() == NumberBoxValidationMode::InvalidInputOverwritten {
            let (low, high) = range();
            clamp_to(raw, low, high)
        } else {
            raw
        }
    };
    let display_text = move || draft.get().unwrap_or_else(|| format_value(shown()));

    let propose: Rc<dyn Fn(f64)> = Rc::new(move |next: f64| {
        if same(shown(), next) {
            return;
        }
        pending.set(Some(next));
        (change.get())(next);
        after_render(move || {
            pending.try_set(None);
        });
    });

    // WinUI's `ValidateInput`: interpret the draft, write the value, and let
    // the answer (or the old value) show again. Returns the value the field
    // displays afterwards, which is the base a spin step adds to.
    let validate: Rc<dyn Fn() -> f64> = {
        let propose = propose.clone();
        Rc::new(move || {
            let Some(text) = draft.get_untracked() else {
                return shown();
            };
            let parsed = interpret(&text, settings.accepts_expression.get_untracked());
            match parsed {
                Some(number) => {
                    let next = match settings.validation_mode.get_untracked() {
                        NumberBoxValidationMode::InvalidInputOverwritten => {
                            let (low, high) =
                                bounds(settings.min.get_untracked(), settings.max.get_untracked());
                            clamp_to(number, low, high)
                        }
                        NumberBoxValidationMode::Disabled => number,
                    };
                    let text_changes = !same(shown(), next);
                    draft.set(None);
                    propose(next);
                    if text_changes {
                        after_answer(move || anchor.set_selection(u32::MAX, u32::MAX));
                    }
                    shown()
                }
                None => {
                    if settings.validation_mode.get_untracked()
                        == NumberBoxValidationMode::InvalidInputOverwritten
                    {
                        draft.set(None);
                        after_answer(move || anchor.set_selection(u32::MAX, u32::MAX));
                    }
                    shown()
                }
            }
        })
    };

    // `StepValue`: first accept whatever the draft says, then add `delta`
    // (signed) with wrapping or clamping.
    let step: Rc<dyn Fn(f64)> = {
        let validate = validate.clone();
        let propose = propose.clone();
        Rc::new(move |delta: f64| {
            if settings.disabled.get_untracked() || delta.is_nan() {
                return;
            }
            let base = validate();
            if base.is_nan() {
                return;
            }
            let (low, high) = bounds(settings.min.get_untracked(), settings.max.get_untracked());
            let next = step_value(
                base,
                delta,
                low,
                high,
                settings.wrap.get_untracked(),
                settings.validation_mode.get_untracked(),
            );
            if next.is_nan() {
                return;
            }
            if draft.get_untracked().is_some() {
                draft.set(None);
            }
            propose(next);
            after_answer(move || anchor.set_selection(u32::MAX, u32::MAX));
        })
    };

    let up_enabled_flag: Rc<dyn Fn() -> bool> =
        Rc::new(move || !settings.disabled.get_untracked() && up_enabled(shown(), settings, true));
    let down_enabled_flag: Rc<dyn Fn() -> bool> =
        Rc::new(move || !settings.disabled.get_untracked() && up_enabled(shown(), settings, false));
    let up_on_step: Rc<dyn Fn()> = {
        let step = step.clone();
        Rc::new(move || step(settings.small_change.get_untracked()))
    };
    let down_on_step: Rc<dyn Fn()> = {
        let step = step.clone();
        Rc::new(move || step(-settings.small_change.get_untracked()))
    };
    let a11y_step = step.clone();

    // The keys the TextBox would consume for caret movement still reach the
    // window binding; they only step while the field is focused.
    {
        let step = step.clone();
        effect(move || {
            if !focused.get() || settings.disabled.get() {
                return;
            }
            for (name, sign, large) in [
                ("up", 1.0, false),
                ("down", -1.0, false),
                ("pageup", 1.0, true),
                ("pagedown", -1.0, true),
            ] {
                let step = step.clone();
                on_key_with(
                    name,
                    KeyOptions {
                        when: When::Always,
                        repeat: true,
                        ..KeyOptions::default()
                    },
                    move |_| {
                        if settings.disabled.get_untracked() {
                            return;
                        }
                        let amount = if large {
                            settings.large_change.get_untracked()
                        } else {
                            settings.small_change.get_untracked()
                        };
                        step(sign * amount);
                    },
                );
            }
            // Escape restores the value's text and stays in the field, as
            // WinUI's handled KeyUp does. NSH's own Escape path also walks
            // the focus away from the input, so this binding consumes it
            // before the editor hears it.
            let draft = draft;
            on_key_with(
                "escape",
                KeyOptions {
                    when: When::Always,
                    ..KeyOptions::default()
                },
                move |_| {
                    if draft.get_untracked().is_some() {
                        draft.set(None);
                    }
                },
            );
        });
    }

    effect(move || {
        if settings.disabled.get() {
            focused.set(false);
            popup_open.set(false);
            popup_pressed.set(false);
        }
    });
    effect(move || {
        if settings.spin_button_placement.get() != NumberBoxSpinButtonPlacement::Compact {
            popup_open.set(false);
            popup_pressed.set(false);
        }
    });
    // A new value from outside replaces uncommitted text, as WinUI's
    // `UpdateTextToValue` does when `Value` changes.
    effect(move || {
        let next = value.get();
        if !same(last.get(), next) {
            last.replace(next);
            draft.set(None);
        }
    });

    let accessible_label = move || -> SharedString {
        let header_text = header.get().unwrap_or_default();
        if header_text.is_empty() {
            settings.placeholder.get().to_string().into()
        } else {
            header_text
        }
    };
    let right_inset = move || match settings.spin_button_placement.get() {
        NumberBoxSpinButtonPlacement::Hidden => TEXT_INSET,
        NumberBoxSpinButtonPlacement::Compact => TEXT_INSET + COMPACT_INSET,
        NumberBoxSpinButtonPlacement::Inline => INLINE_INSET,
    };

    let wheel_step = step.clone();
    let input = {
        let validate_for_blur = validate.clone();
        input()
            .element_ref(&anchor)
            .label(accessible_label)
            .value(display_text)
            .placeholder(move || settings.placeholder.get().to_string())
            .disabled(move || settings.disabled.get())
            .focusable(move || !settings.disabled.get())
            .select_text_on_focus(true)
            // NSH's input still takes the caret from a press while disabled;
            // a read-only field (how the base pickers mark theirs) keeps the
            // disabled box from being edited and the focus handler below
            // gives the focus back.
            .readonly(move || settings.disabled.get())
            // NSH's single-line input blurs when Enter is submitted unless
            // asked to keep focus (`BlurAndSubmit`). WinUI commits the typed
            // number on Enter and leaves the caret in the field, so its
            // following keys still edit the same text.
            .submit_behavior(SubmitBehavior::Submit)
            .on_change(move |text: &str| {
                if settings.disabled.get_untracked() {
                    return;
                }
                draft.set(Some(text.to_owned()));
            })
            .on_key_press(move |key: &str| {
                if settings.disabled.get_untracked() {
                    return;
                }
                if key == "Enter" {
                    validate();
                }
            })
            .on_focus(move || {
                if settings.disabled.get_untracked() {
                    anchor.blur();
                    return;
                }
                focused.set(true);
                if settings.spin_button_placement.get_untracked()
                    == NumberBoxSpinButtonPlacement::Compact
                {
                    popup_open.set(true);
                }
            })
            .on_blur(move || {
                focused.set(false);
                if popup_open.get_untracked() {
                    let validate = validate_for_blur.clone();
                    // Let a press that is starting on a popup spin button
                    // register first; otherwise close and validate behind it.
                    nsh_core::element::request_animation_frame(move |_| {
                        if focused.get_untracked() || popup_pressed.get_untracked() {
                            return;
                        }
                        popup_open.set(false);
                        validate();
                    });
                } else {
                    validate_for_blur();
                }
            })
            .on_wheel(move |event: &WheelEvent| {
                if settings.disabled.get_untracked() || !focused.get_untracked() {
                    return;
                }
                let y = event.delta.points(Points(1.0)).y.0;
                if y == 0.0 {
                    return;
                }
                let amount = settings.small_change.get_untracked();
                // NSH reports the wheel in scrolling coordinates: rolling it
                // away (WinUI's positive MouseWheelDelta) is a negative `dy`.
                // WinUI steps up for a positive delta and down for a negative one.
                wheel_step(if y < 0.0 { amount } else { -amount });
            })
            .h_full()
            .w_full()
            .pl(px(TEXT_LEFT_INSET))
            .pr(px(right_inset()))
            .border(px(0.0))
            .bg(AdaptiveColor::TRANSPARENT)
            .text_size(px(14.0))
            .text_color(move || {
                if settings.disabled.get() {
                    p.disabled_text
                } else {
                    p.ink
                }
            })
            .placeholder_color(move || {
                if settings.disabled.get() {
                    color(p.disabled_text)
                } else {
                    color(p.muted)
                }
            })
            .caret_color(move || color(p.ink))
            .selection_color(move || color(p.focus))
    };

    // The rounded fill and border live on a non-interactive underlay so the
    // focused 2 DIP bottom edge does not move the input or its text.
    let chrome = view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .rounded(px(FIELD_RADIUS))
        .border(px(FIELD_BORDER))
        .border_color(move || {
            if p.high_contrast {
                p.ink
            } else if focused.get() || settings.disabled.get() {
                Palette::CONTROL_EDGE
            } else {
                Palette::TEXT_FIELD_EDGE
            }
        })
        .border_b(move || {
            // The focused bottom edge is painted by `focus_stroke` below so
            // its two-DIP line follows the same rounded corner arc as the
            // template. NSH's per-side border otherwise leaves the last
            // device pixels square at the right-hand cap.
            px(if focused.get() && !settings.disabled.get() {
                0.0
            } else {
                1.0
            })
        })
        .border_b_color(move || {
            if settings.disabled.get() {
                Palette::CONTROL_EDGE
            } else if focused.get() {
                p.focus
            } else if p.high_contrast {
                p.ink
            } else {
                Palette::TEXT_FIELD_EDGE
            }
        })
        .bg(move || {
            if settings.disabled.get() {
                p.control_fill_disabled
            } else if focused.get() {
                p.surface
            } else {
                p.control_fill
            }
        })
        .group_hover_named(FIELD_GROUP, move |style| {
            style.bg(move || {
                if settings.disabled.get() {
                    p.control_fill_disabled
                } else if focused.get() {
                    p.surface
                } else {
                    p.control_fill_hover
                }
            })
        });

    // WinUI paints the field border with `TextControlElevationBorderBrush`: a
    // vertical gradient that stays at the soft `ControlStrokeColorDefault`
    // stop except over the bottom 2 DIP, where it reaches
    // `ControlStrongStrokeColorDefault`. NSH strokes one colour per side and
    // splits a rounded corner along its diagonal, so the soft ring stays the
    // chrome's uniform border and the fade is added over it as a
    // transparent-to-strong gradient: a 2 DIP band along the bottom edge and
    // a disc per bottom corner, masked to the 1 DIP arc ring. The added alpha
    // is the strong stop minus the soft stroke's share, so both layers
    // composite to the strong stop. Focus, disabled and high contrast keep
    // the flat strokes drawn by the chrome.
    let elevation_stroke = when(
        move || !p.high_contrast && !focused.get() && !settings.disabled.get(),
        move || {
            view()
                .absolute()
                .inset_0()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(
                    view()
                        .absolute()
                        .bottom(px(0.0))
                        .left(px(FIELD_RADIUS))
                        .right(px(FIELD_RADIUS))
                        .h(px(FIELD_GRADIENT_FADE * 2.0))
                        .inline_style(move || {
                            let gradient = Gradient {
                                kind: GradientKind::Linear { angle: deg(180.0) },
                                stops: vec![
                                    (transparent_black(), px(0.0)).into(),
                                    (
                                        color(Palette::TEXT_FIELD_EDGE_FADE),
                                        px(FIELD_GRADIENT_FADE),
                                    )
                                        .into(),
                                    (
                                        color(Palette::TEXT_FIELD_EDGE_FADE),
                                        px(FIELD_GRADIENT_FADE * 2.0),
                                    )
                                        .into(),
                                ],
                                repeating: false,
                            };
                            Style::from_decls([StyleDecl::Set(
                                StyleKey::BackgroundImage,
                                PropertyValue::Gradients(vec![gradient].into()),
                            )])
                        }),
                )
                .child(field_corner(false))
                .child(field_corner(true))
        },
    );

    let focus_stroke = when(
        move || focused.get() && !settings.disabled.get(),
        move || {
            view()
                .absolute()
                .inset_0()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(
                    view()
                        .absolute()
                        .bottom(px(0.0))
                        .left(px(FIELD_RADIUS))
                        .right(px(FIELD_RADIUS))
                        .h(px(FIELD_RADIUS / 2.0))
                        .bg(move || p.focus),
                )
                .child(focus_corner(false, p.focus))
                .child(focus_corner(true, p.focus))
        },
    );

    let header_element = when(
        move || header.get().is_some_and(|text| !text.is_empty()),
        move || {
            text_label(move || header.get().unwrap_or_default())
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(move || {
                    if settings.disabled.get() {
                        p.disabled_text
                    } else {
                        p.ink
                    }
                })
        },
    );

    let compact_indicator = when(
        move || settings.spin_button_placement.get() == NumberBoxSpinButtonPlacement::Compact,
        move || {
            view()
                .absolute()
                .right(px(8.0))
                .top(px(0.0))
                .bottom(px(0.0))
                .w(px(12.0))
                .flex()
                .items_center()
                .justify_center()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                // `PopupIndicator` Text="&#xEC8F;", FontSize 12.
                .child(symbol_glyph(
                    "\u{EC8F}",
                    "chevron_up_down",
                    GLYPH_SIZE,
                    move || {
                        if settings.disabled.get() {
                            p.disabled_text
                        } else {
                            p.muted
                        }
                    },
                ))
        },
    );

    let inline_up_enabled = up_enabled_flag.clone();
    let inline_down_enabled = down_enabled_flag.clone();
    let inline_up_step = up_on_step.clone();
    let inline_down_step = down_on_step.clone();
    let inline_buttons = when(
        move || settings.spin_button_placement.get() == NumberBoxSpinButtonPlacement::Inline,
        move || {
            let up = spin_button(
                p,
                inline_up(),
                inline_up_enabled.clone(),
                inline_up_step.clone(),
                None,
                None,
            );
            let down = spin_button(
                p,
                inline_down(),
                inline_down_enabled.clone(),
                inline_down_step.clone(),
                None,
                None,
            );
            view()
                .child(
                    view()
                        .absolute()
                        .right(px(0.0))
                        .top(px(0.0))
                        .w(px(INLINE_INSET))
                        .h(px(FIELD_HEIGHT))
                        .focusable(false)
                        .accessibility_elements_hidden(true)
                        .on_press(|| {}),
                )
                .child(up)
                .child(down)
        },
    );

    let field = view()
        .element_ref(&field_anchor)
        .relative()
        .flex()
        .flex_row()
        .w_full()
        .min_w(px(MIN_WIDTH))
        .h(px(FIELD_HEIGHT))
        .p(px(FIELD_BORDER))
        .group_named(FIELD_GROUP)
        .role(AccessibilityRole::Spinbutton)
        .optional_label(move || Some(accessible_label()))
        .accessibility_value(move || {
            let current = shown();
            if current.is_nan() {
                return None;
            }
            let (low, high) = range();
            Some(AccessibilityValue {
                min: Some(to_f32(low)),
                max: Some(to_f32(high)),
                now: Some(to_f32(current)),
                text: None,
            })
        })
        .accessibility_actions(vec![
            AccessibilityActionDef {
                name: "increment".into(),
                label: None,
            },
            AccessibilityActionDef {
                name: "decrement".into(),
                label: None,
            },
        ])
        .on_accessibility_action(move |name: &str| match name {
            "increment" => a11y_step(settings.small_change.get_untracked()),
            "decrement" => a11y_step(-settings.small_change.get_untracked()),
            _ => {}
        })
        .disabled(move || settings.disabled.get())
        // The text field is the single tab stop; the Spinner role on this
        // wrapper would otherwise be a second, chrome-less focus stop.
        .focusable(false)
        .child(chrome)
        .child(elevation_stroke)
        .child(focus_stroke)
        .child(input)
        .child(compact_indicator)
        .child(inline_buttons);

    let popup_button_pressed = Rc::new(move |pressed: bool| popup_pressed.set(pressed));
    let popup_up_enabled = up_enabled_flag.clone();
    let popup_down_enabled = down_enabled_flag.clone();
    let popup_up_step: Rc<dyn Fn()> = {
        let step = step.clone();
        Rc::new(move || {
            step(settings.small_change.get_untracked());
            after_answer(move || anchor.focus());
        })
    };
    let popup_down_step: Rc<dyn Fn()> = {
        let step = step.clone();
        Rc::new(move || {
            step(-settings.small_change.get_untracked());
            after_answer(move || anchor.focus());
        })
    };
    let popup_down_flag = {
        let pressed = popup_button_pressed.clone();
        Rc::new(move || pressed(false))
    };
    let popup_up_flag = {
        let pressed = popup_button_pressed.clone();
        Rc::new(move || pressed(false))
    };
    let popup_content = move || {
        let up = spin_button(
            p,
            popup_up(),
            popup_up_enabled.clone(),
            popup_up_step.clone(),
            Some(Rc::new({
                let pressed = popup_button_pressed.clone();
                move || pressed(true)
            })),
            Some(popup_up_flag.clone()),
        );
        let down = spin_button(
            p,
            popup_down(),
            popup_down_enabled.clone(),
            popup_down_step.clone(),
            Some(Rc::new({
                let pressed = popup_button_pressed.clone();
                move || pressed(true)
            })),
            Some(popup_down_flag.clone()),
        );
        view()
            .flex()
            .flex_col()
            .gap(px(POPUP_GAP))
            .p(px(POPUP_PADDING))
            .rounded(px(POPUP_RADIUS))
            .border(px(1.0))
            .border_color(move || p.flyout_edge())
            .bg(p.surface)
            .style_with(move |style| p.theme_shadow(style, POPUP_SHADOW))
            .child(up)
            .child(down)
    };

    let root = view()
        .flex_col()
        .gap(px(HEADER_GAP))
        .w_full()
        .child(header_element)
        .child(field);

    root.child(when(
        move || {
            popup_open.get()
                && settings.spin_button_placement.get() == NumberBoxSpinButtonPlacement::Compact
        },
        move || {
            overlay()
                .anchor(&field_anchor)
                .placement(Placement::Bottom)
                .align(Align::End)
                .offset(px(0.0))
                .margin(px(8.0))
                .on_press_outside(move |_: &Point<Points>| {
                    popup_pressed.set(false);
                    popup_open.set(false);
                })
                .on_cancel(move || {
                    // Escape restores the value's text. In WinUI the flyout
                    // is not light-dismissed by Escape; it closes on losing
                    // the focus, so the field stays open behind the caret.
                    popup_pressed.set(false);
                    if draft.get_untracked().is_some() {
                        draft.set(None);
                    }
                })
                .child(popup_content())
                .into_element()
        },
    ))
}

fn up_enabled(value: f64, settings: NumberBoxSettings, up: bool) -> bool {
    can_step(
        value,
        up,
        settings.min.get_untracked(),
        settings.max.get_untracked(),
        settings.wrap.get_untracked(),
        settings.validation_mode.get_untracked(),
    )
}

/// One of the two bottom corners of the field's elevation fade.
///
/// WinUI's `TextControlElevationBorderBrush` is a vertical gradient: the
/// strong stop sits on the field's bottom edge and fades to the soft stop 2
/// DIP higher. NSH strokes a border in one colour per side, so the chrome
/// draws the whole ring at the soft stop and this corner adds the rest of
/// the fade: an 8 DIP disc whose background is transparent down to its 6th
/// DIP (the field's last 2 DIP when the disc sits 4 DIP above the bottom),
/// then ramps to the added alpha and holds it to the bottom edge. A radial
/// mask keeps only the 1 DIP ring of the corner arc and the quarter-disc
/// clip (`rounded_bl` / `rounded_br` + `overflow_hidden`) the corner itself.
/// The mask feather at the ring's inner edge antialiases it; the wrapper's
/// quarter-disc clip is the outer one.
fn field_corner(right: bool) -> View {
    let disc = view()
        .absolute()
        .top(px(-FIELD_RADIUS))
        .left(px(if right { -FIELD_RADIUS } else { 0.0 }))
        .w(px(FIELD_RADIUS * 2.0))
        .h(px(FIELD_RADIUS * 2.0))
        .rounded(px(FIELD_RADIUS))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .mask_radial(move || {
            let stops: Vec<ColorStop> = vec![
                (transparent_black(), percentage(0.0)).into(),
                (transparent_black(), percentage(FIELD_ARC_INNER)).into(),
                (black(), percentage(FIELD_ARC_FEATHER)).into(),
                (black(), percentage(1.0)).into(),
            ];
            stops
        })
        .inline_style(move || {
            let top = FIELD_RADIUS * 2.0;
            let gradient = Gradient {
                kind: GradientKind::Linear { angle: deg(180.0) },
                stops: vec![
                    (transparent_black(), px(0.0)).into(),
                    (transparent_black(), px(top - FIELD_GRADIENT_FADE * 2.0)).into(),
                    (
                        color(Palette::TEXT_FIELD_EDGE_FADE),
                        px(top - FIELD_GRADIENT_FADE),
                    )
                        .into(),
                    (color(Palette::TEXT_FIELD_EDGE_FADE), px(top)).into(),
                ],
                repeating: false,
            };
            Style::from_decls([StyleDecl::Set(
                StyleKey::BackgroundImage,
                PropertyValue::Gradients(vec![gradient].into()),
            )])
        });
    let wrapper = view()
        .absolute()
        .bottom(px(0.0))
        .w(px(FIELD_RADIUS))
        .h(px(FIELD_RADIUS))
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true);
    let wrapper = if right {
        wrapper.right(px(0.0)).rounded_br(px(FIELD_RADIUS))
    } else {
        wrapper.left(px(0.0)).rounded_bl(px(FIELD_RADIUS))
    };
    wrapper.child(disc)
}

/// One of the two bottom corners of the focused two-DIP stroke.
///
/// A per-side NSH border does not clip the focused bottom edge to the rounded
/// corner at device-pixel precision. This quarter-disc keeps the focus line
/// continuous while making its final pixels recede along the same arc as the
/// unselected field border.
fn focus_corner(right: bool, focus: AdaptiveColor) -> View {
    let disc = view()
        .absolute()
        .top(px(-FIELD_RADIUS))
        .left(px(if right { -FIELD_RADIUS } else { 0.0 }))
        .w(px(FIELD_RADIUS * 2.0))
        .h(px(FIELD_RADIUS * 2.0))
        .rounded(px(FIELD_RADIUS))
        .bg(move || focus)
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .mask_radial(move || {
            vec![
                (
                    transparent_black(),
                    percentage(2.0 / (FIELD_RADIUS * std::f32::consts::SQRT_2)),
                )
                    .into(),
                (black(), percentage(1.0)).into(),
            ]
        });
    let wrapper = view()
        .absolute()
        .bottom(px(0.0))
        .w(px(FIELD_RADIUS))
        .h(px(FIELD_RADIUS))
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true);
    let wrapper = if right {
        wrapper.right(px(0.0)).rounded_br(px(FIELD_RADIUS))
    } else {
        wrapper.left(px(0.0)).rounded_bl(px(FIELD_RADIUS))
    };
    wrapper.child(disc)
}

/// One spin button: a hit target over a group-styled underlay, with the glyph
/// centred inside. The underlay has no outline: `NumberBoxSpinButtonStyle`
/// sets `BorderThickness` to `0,1,1,1`, but the template's `RepeatButton`
/// brushes redirect `RepeatButtonBorderBrush` to `TextControlButtonBorderBrush`,
/// which is transparent in the light, dark and high-contrast dictionaries.
/// It rests transparent the way upstream's `TextControlButtonBackground` does
/// and only gains the subtle fill under the pointer or while pressed.
fn spin_button(
    p: Palette,
    spec: SpinSpec,
    enabled: Rc<dyn Fn() -> bool>,
    on_step: Rc<dyn Fn()>,
    on_down: Option<Rc<dyn Fn()>>,
    on_up: Option<Rc<dyn Fn()>>,
) -> View {
    let theme = FluentTheme::current();
    let hover_enabled = enabled.clone();
    let active_enabled = enabled.clone();
    let disabled_state = enabled.clone();
    let press_enabled = enabled.clone();

    let underlay = view()
        .absolute()
        .inset_0()
        .rounded(px(FIELD_RADIUS))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .group_hover_named(spec.group, move |style| {
            style.bg(move || {
                if hover_enabled() {
                    p.subtle_fill_hover
                } else {
                    AdaptiveColor::TRANSPARENT
                }
            })
        })
        .group_active_named(spec.group, move |style| {
            style.bg(move || {
                if active_enabled() {
                    p.subtle_fill_pressed
                } else {
                    AdaptiveColor::TRANSPARENT
                }
            })
        })
        // The fill fades the way the upstream repeat-button template's
        // `BrushTransition` does; reduced motion switches it instantly.
        .transition_colors()
        .duration(move || {
            if theme.reduced_motion() {
                0.0
            } else {
                SPIN_FILL_TRANSITION_MS
            }
        })
        .ease_linear();

    let mut root = if spec.inline {
        view()
            .absolute()
            .right(px(spec.right))
            .top(px(spec.top))
            .w(px(spec.width))
            .h(px(spec.height))
    } else {
        view().w(px(spec.width)).h(px(spec.height))
    };
    root = root
        .flex()
        .items_center()
        .justify_center()
        .group_named(spec.group)
        .focusable(false)
        .role(AccessibilityRole::Button)
        .label(spec.label)
        .disabled(move || !disabled_state())
        .child(underlay)
        .on_press(move || {
            if press_enabled() {
                on_step();
            }
        });
    if let Some(on_down) = on_down {
        root = root.on_press_down(move |_: &PressEvent| on_down());
    }
    if let Some(on_up) = on_up {
        root = root.on_press_up(move |_: &PressEvent| on_up());
    }
    root = root.child(symbol_glyph(spec.codepoint, spec.glyph, spec.size, p.muted));
    root
}

/// One `SymbolThemeFontFamily` character the template sets on a TextBlock or
/// on the spin `RepeatButton`'s `Content`, drawn at that element's `FontSize`:
/// `E70E` / `E70D` for the inline buttons (14 DIP, `TemplateBinding FontSize`)
/// and the popup buttons (16 DIP), `EC8F` for the compact indicator (12 DIP).
///
/// On Windows the glyph is drawn by Segoe Fluent Icons itself — the family
/// WinUI's `SymbolThemeFontFamily` resolves to — so the character's ink and
/// proportions are the template's. Where that family is not installed (Windows
/// 10) or does not map the character, and on other platforms, the pack's
/// Fluent System Icon of the same meaning is fitted into a box of the same DIP
/// size instead. [`symbol_font_has_glyph`] answers the first half of that.
fn symbol_glyph(
    codepoint: &'static str,
    fallback: &'static str,
    size: f32,
    color: impl IntoReactive<AdaptiveColor>,
) -> AnyElement {
    #[cfg(windows)]
    let in_symbol_font = codepoint.chars().next().is_some_and(symbol_font_has_glyph);
    #[cfg(not(windows))]
    let in_symbol_font = false;
    if in_symbol_font {
        text_label(codepoint)
            .font_family(SYMBOL_FONT_FAMILY)
            .text_size(px(size))
            .text_color(color)
            .into_element()
    } else {
        // The built-in variants are authored at 16 DIP; the svg box fits that
        // artwork into the template's FontSize, which may be 14, 16 or 12.
        match fluent_glyph(fallback) {
            Some(image) => svg(image).size(px(size)).text_color(color).into_element(),
            None => {
                let arrow = match fallback {
                    "chevron_up" => "↑",
                    "chevron_down" => "↓",
                    _ => "↕",
                };
                text_label(arrow)
                    .text_size(px(size))
                    .text_color(color)
                    .into_element()
            }
        }
    }
}

const SYMBOL_FONT_FAMILY: &str = "Segoe Fluent Icons";

/// Whether the system's `Segoe Fluent Icons` face maps `codepoint`.
///
/// Windows 10 does not ship that family, and an older face may lack one of
/// the three symbols the template uses. Both cases take the built-in icon
/// path; the DirectWrite answer is read once per process (thread-safe) and
/// only then cached, so a system that later gains the font is not consulted
/// again until restart.
#[cfg(windows)]
fn symbol_font_has_glyph(codepoint: char) -> bool {
    use std::sync::OnceLock;
    static COVERAGE: OnceLock<[bool; 3]> = OnceLock::new();
    let coverage = *COVERAGE.get_or_init(symbol_font_coverage);
    match codepoint {
        '\u{E70E}' => coverage[0],
        '\u{E70D}' => coverage[1],
        '\u{EC8F}' => coverage[2],
        _ => false,
    }
}

/// The three template characters: the inline and popup spin glyphs and the
/// compact indicator.
#[cfg(windows)]
const SYMBOL_CODEPOINTS: [u32; 3] = [0xE70E, 0xE70D, 0xEC8F];

#[cfg(windows)]
fn symbol_font_coverage() -> [bool; 3] {
    use windows::Win32::Graphics::DirectWrite::{
        DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_WEIGHT_NORMAL, DWriteCreateFactory, IDWriteFactory,
    };
    use windows::core::{BOOL, HSTRING};

    fn probe() -> Option<[bool; 3]> {
        // SAFETY: plain DirectWrite calls on locally owned COM interfaces;
        // the shared factory outlives the collection and fonts borrowed here.
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
            let mut collection = None;
            factory
                .GetSystemFontCollection(&mut collection, false)
                .ok()?;
            let collection = collection?;
            let (mut index, mut exists) = (0u32, BOOL(0));
            collection
                .FindFamilyName(&HSTRING::from(SYMBOL_FONT_FAMILY), &mut index, &mut exists)
                .ok()?;
            if !exists.as_bool() {
                return Some([false; 3]);
            }
            let family = collection.GetFontFamily(index).ok()?;
            // The symbols live in the face's Regular weight; asking for it
            // explicitly avoids matching a bold or italic face that lacks them.
            let font = family
                .GetFirstMatchingFont(
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                )
                .ok()?;
            let mut coverage = [false; 3];
            for (slot, codepoint) in SYMBOL_CODEPOINTS.iter().enumerate() {
                coverage[slot] = font
                    .HasCharacter(*codepoint)
                    .map(|has| has.as_bool())
                    .unwrap_or(false);
            }
            Some(coverage)
        }
    }

    probe().unwrap_or([false; 3])
}

fn fluent_glyph(name: &str) -> Option<nsh_core::element::ImageSrc> {
    use crate::icons::{IconStyle, icon_variant};
    // The pack has no 14 DIP authored size; the 16 DIP artwork is fitted into
    // the template's box by the svg element.
    icon_variant(name, 16, IconStyle::Regular, None)
        .and_then(|variant| variant.svg_markup().ok())
        .map(|markup| nsh_core::element::ImageSrc::svg_markup(&markup))
}

fn to_f32(value: f64) -> f32 {
    if value.is_nan() {
        return 0.0;
    }
    if value > f32::MAX as f64 {
        f32::MAX
    } else if value < f32::MIN as f64 {
        f32::MIN
    } else {
        value as f32
    }
}

// ---------------------------------------------------------------------------
// Values, parsing and stepping (kept free of UI so they can be unit tested).
// ---------------------------------------------------------------------------

/// WinUI's equality for values: two missing values are equal, everything
/// else compares by number.
fn same(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a == b
}

/// The ordered bounds. WinUI coerces a bound that crosses the other back
/// towards it; here a crossed pair is simply ordered, and `NaN` falls back to
/// the default end of the range.
fn bounds(min: f64, max: f64) -> (f64, f64) {
    let low = if min.is_nan() { -f64::MAX } else { min };
    let high = if max.is_nan() { f64::MAX } else { max };
    if low <= high {
        (low, high)
    } else {
        (high, low)
    }
}

/// Clamp a value into `[min, max]`; `NaN` stays missing.
fn clamp_to(value: f64, min: f64, max: f64) -> f64 {
    if value.is_nan() {
        return value;
    }
    let (low, high) = bounds(min, max);
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

/// WinUI's `SignificantDigitsNumberRounder` with 10 digits, then the
/// culture-invariant shortest decimal text for the rounded number. `NaN`
/// shows as an empty string; `-0` shows as `0`.
fn format_value(value: f64) -> String {
    if value.is_nan() {
        return String::new();
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let rounded: f64 = format!("{value:.9e}").parse().unwrap_or(value);
    format!("{rounded}")
}

/// A plain number: optional sign, digits with an optional decimal point and
/// exponent. Only finite values qualify, so `NaN` and infinities are never
/// typed in as numbers.
fn parse_number(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let value: f64 = text.parse().ok()?;
    value.is_finite().then_some(value)
}

/// WinUI's `NumberBoxParser`: infix arithmetic with `+ - * / ^` and
/// parentheses, left-associative operators of precedence `^` > `* /` > `+ -`.
/// A leading `-` is part of a number literal. `None` is a syntax error; a
/// division by zero evaluates to `NaN` and leaves the rest of the arithmetic
/// to propagate it.
fn evaluate_expression(text: &str) -> Option<f64> {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Token {
        Number(f64),
        Operator(char),
        Open,
        Close,
    }

    let mut tokens: Vec<Token> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    let mut index = 0;
    let mut expect_number = true;
    while index < chars.len() {
        let c = chars[index];
        if c == ' ' {
            index += 1;
            continue;
        }
        if expect_number {
            if c == '(' {
                tokens.push(Token::Open);
                index += 1;
                continue;
            }
            let start = index;
            if c == '-' {
                index += 1;
            }
            let digits = index;
            while index < chars.len()
                && !matches!(chars[index], '+' | '-' | '*' | '/' | '^' | '(' | ')')
                && !chars[index].is_whitespace()
            {
                index += 1;
            }
            if index == digits {
                return None;
            }
            let number: String = chars[start..index].iter().collect();
            let value: f64 = number.parse().ok()?;
            tokens.push(Token::Number(value));
            expect_number = false;
        } else {
            match c {
                '+' | '-' | '*' | '/' | '^' => {
                    tokens.push(Token::Operator(c));
                    index += 1;
                    expect_number = true;
                }
                ')' => {
                    tokens.push(Token::Close);
                    index += 1;
                }
                _ => return None,
            }
        }
    }
    if expect_number || tokens.is_empty() {
        return None;
    }

    fn precedence(operator: char) -> u8 {
        match operator {
            '+' | '-' => 0,
            '*' | '/' => 1,
            '^' => 2,
            _ => 0,
        }
    }

    let mut output: Vec<Token> = Vec::new();
    let mut operators: Vec<Token> = Vec::new();
    for token in tokens {
        match token {
            Token::Number(_) => output.push(token),
            Token::Open => operators.push(token),
            Token::Close => loop {
                match operators.pop()? {
                    Token::Open => break,
                    other => output.push(other),
                }
            },
            Token::Operator(incoming) => {
                while let Some(Token::Operator(top)) = operators.last().copied() {
                    if precedence(top) < precedence(incoming) {
                        break;
                    }
                    operators.pop();
                    output.push(Token::Operator(top));
                }
                operators.push(token);
            }
        }
    }
    while let Some(operator) = operators.pop() {
        if operator == Token::Open {
            return None;
        }
        output.push(operator);
    }

    let mut stack: Vec<f64> = Vec::new();
    for token in output {
        match token {
            Token::Number(value) => stack.push(value),
            Token::Operator(operator) => {
                let right = stack.pop()?;
                let left = stack.pop()?;
                let result = match operator {
                    '+' => left + right,
                    '-' => left - right,
                    '*' => left * right,
                    '/' => {
                        if right == 0.0 {
                            f64::NAN
                        } else {
                            left / right
                        }
                    }
                    '^' => left.powf(right),
                    _ => return None,
                };
                stack.push(result);
            }
            Token::Open | Token::Close => return None,
        }
    }
    if stack.len() == 1 { stack.pop() } else { None }
}

/// What the text means: `Some(NaN)` for an empty (cleared) field, `Some(n)`
/// for a number, and `None` for text the current mode cannot accept. A
/// non-finite result (an overflow such as `10^400`) is not accepted; the
/// `NaN` a division by zero produces is passed on so the caller clears the
/// value, as WinUI's `ValidateInput` does.
fn interpret(text: &str, accepts_expression: bool) -> Option<f64> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Some(f64::NAN);
    }
    let value = if accepts_expression {
        evaluate_expression(trimmed)?
    } else {
        parse_number(trimmed)?
    };
    if value.is_nan() || value.is_finite() {
        Some(value)
    } else {
        None
    }
}

/// `StepValue`'s arithmetic once the draft has been validated.
fn step_value(
    value: f64,
    delta: f64,
    min: f64,
    max: f64,
    wrap: bool,
    mode: NumberBoxValidationMode,
) -> f64 {
    if value.is_nan() || delta.is_nan() {
        return value;
    }
    let (low, high) = bounds(min, max);
    let next = value + delta;
    if wrap {
        if next > high {
            return low;
        }
        if next < low {
            return high;
        }
        return next;
    }
    match mode {
        NumberBoxValidationMode::InvalidInputOverwritten => {
            if next < low {
                low
            } else if next > high {
                high
            } else {
                next
            }
        }
        NumberBoxValidationMode::Disabled => next,
    }
}

/// `UpdateSpinButtonEnabled`: both buttons are off for a missing value; both
/// are on when wrapping or when the caller validates; otherwise the upper one
/// needs room below the maximum and the lower one room above the minimum.
fn can_step(
    value: f64,
    up: bool,
    min: f64,
    max: f64,
    wrap: bool,
    mode: NumberBoxValidationMode,
) -> bool {
    if value.is_nan() {
        return false;
    }
    if wrap || mode == NumberBoxValidationMode::Disabled {
        return true;
    }
    let (low, high) = bounds(min, max);
    if up { value < high } else { value > low }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_defaults_match_winui() {
        assert_eq!(
            NumberBoxSpinButtonPlacement::default(),
            NumberBoxSpinButtonPlacement::Hidden
        );
        assert_eq!(
            NumberBoxValidationMode::default(),
            NumberBoxValidationMode::InvalidInputOverwritten
        );
    }

    #[test]
    fn missing_values_are_equal_only_to_each_other() {
        assert!(same(f64::NAN, f64::NAN));
        assert!(same(1.0, 1.0));
        assert!(!same(1.0, 2.0));
        assert!(!same(f64::NAN, 0.0));
        assert!(!same(0.0, f64::NAN));
    }

    #[test]
    fn crossed_bounds_are_ordered_and_nan_falls_back() {
        assert_eq!(bounds(0.0, 10.0), (0.0, 10.0));
        assert_eq!(bounds(10.0, 0.0), (0.0, 10.0));
        assert_eq!(bounds(f64::NAN, 5.0), (-f64::MAX, 5.0));
        assert_eq!(bounds(5.0, f64::NAN), (5.0, f64::MAX));
    }

    #[test]
    fn clamping_leaves_missing_alone() {
        assert!(clamp_to(f64::NAN, 0.0, 10.0).is_nan());
        assert_eq!(clamp_to(-5.0, 0.0, 10.0), 0.0);
        assert_eq!(clamp_to(15.0, 0.0, 10.0), 10.0);
        assert_eq!(clamp_to(5.0, 0.0, 10.0), 5.0);
        assert_eq!(clamp_to(f64::INFINITY, 0.0, 10.0), 10.0);
    }

    #[test]
    fn formatting_rounds_to_ten_significant_digits() {
        assert_eq!(format_value(f64::NAN), "");
        assert_eq!(format_value(0.0), "0");
        assert_eq!(format_value(-0.0), "0");
        assert_eq!(format_value(1.0), "1");
        assert_eq!(format_value(-2.5), "-2.5");
        assert_eq!(format_value(0.1 + 0.2), "0.3");
        assert_eq!(format_value(1.0 / 3.0), "0.3333333333");
        assert_eq!(format_value(12345678901.0), "12345678900");
        assert_eq!(format_value(1.0e20), "100000000000000000000");
    }

    #[test]
    fn plain_numbers_are_trimmed_and_finite() {
        assert_eq!(parse_number(" 42 "), Some(42.0));
        assert_eq!(parse_number("-3.5"), Some(-3.5));
        assert_eq!(parse_number("1e3"), Some(1000.0));
        assert_eq!(parse_number("+7"), Some(7.0));
        assert_eq!(parse_number("1,5"), None);
        assert_eq!(parse_number("abc"), None);
        assert_eq!(parse_number(""), None);
        assert_eq!(parse_number("NaN"), None);
        assert_eq!(parse_number("inf"), None);
        assert_eq!(parse_number("1e999"), None);
    }

    #[test]
    fn expressions_follow_winui_precedence_and_parentheses() {
        assert_eq!(evaluate_expression("1+2*3"), Some(7.0));
        assert_eq!(evaluate_expression("(1+2)*3"), Some(9.0));
        assert_eq!(evaluate_expression("10 - 4 - 3"), Some(3.0));
        assert_eq!(evaluate_expression("8 / 4 / 2"), Some(1.0));
        assert_eq!(evaluate_expression("2 ^ 3 ^ 2"), Some(64.0));
        assert_eq!(evaluate_expression("((2))"), Some(2.0));
        assert_eq!(evaluate_expression("1.5 * 2"), Some(3.0));
        assert_eq!(evaluate_expression("7.5 % 2"), None);
        assert_eq!(evaluate_expression("7 mod 2"), None);
    }

    #[test]
    fn expressions_carry_a_signed_number_literal() {
        assert_eq!(evaluate_expression("-3^2"), Some(9.0));
        assert_eq!(evaluate_expression("2*-3"), Some(-6.0));
        assert_eq!(evaluate_expression("5--3"), Some(8.0));
        assert_eq!(evaluate_expression("2^-3"), Some(0.125));
        assert_eq!(evaluate_expression("--3"), None);
        assert_eq!(evaluate_expression("2+-3"), Some(-1.0));
    }

    #[test]
    fn broken_expressions_are_rejected() {
        assert_eq!(evaluate_expression(""), None);
        assert_eq!(evaluate_expression("   "), None);
        assert_eq!(evaluate_expression("1+"), None);
        assert_eq!(evaluate_expression("*2"), None);
        assert_eq!(evaluate_expression("2*(3+4"), None);
        assert_eq!(evaluate_expression("2*3+4)"), None);
        assert_eq!(evaluate_expression("()"), None);
        assert_eq!(evaluate_expression("2 3"), None);
        assert_eq!(evaluate_expression("2(3)"), None);
        assert_eq!(evaluate_expression("abc"), None);
        assert_eq!(evaluate_expression("2+"), None);
    }

    #[test]
    fn division_by_zero_is_missing_not_invalid() {
        assert!(evaluate_expression("1/0").unwrap().is_nan());
        assert!(evaluate_expression("0/0").unwrap().is_nan());
        assert!(evaluate_expression("1/0 + 1").unwrap().is_nan());
    }

    #[test]
    fn overflow_is_not_a_number() {
        assert!(evaluate_expression("10^400").unwrap().is_infinite());
        assert_eq!(interpret("10^400", true), None);
        assert_eq!(interpret("10^400", false), None);
    }

    #[test]
    fn empty_text_clears_and_bad_text_is_rejected() {
        assert!(interpret("", false).unwrap().is_nan());
        assert!(interpret("  \t", false).unwrap().is_nan());
        assert_eq!(interpret("abc", false), None);
        assert_eq!(interpret("1+2", false), None);
        assert_eq!(interpret(" 1 + 2 ", true), Some(3.0));
        assert_eq!(interpret("1,000", true), None);
    }

    #[test]
    fn stepping_clamps_at_the_bounds() {
        let overwritten = NumberBoxValidationMode::InvalidInputOverwritten;
        assert_eq!(step_value(9.5, 1.0, 0.0, 10.0, false, overwritten), 10.0);
        assert_eq!(step_value(0.5, -1.0, 0.0, 10.0, false, overwritten), 0.0);
        assert_eq!(step_value(5.0, 1.0, 0.0, 10.0, false, overwritten), 6.0);
        assert!(step_value(f64::NAN, 1.0, 0.0, 10.0, false, overwritten).is_nan());
        assert_eq!(
            step_value(5.0, f64::NAN, 0.0, 10.0, false, overwritten),
            5.0
        );
    }

    #[test]
    fn wrapping_jumps_to_the_other_bound() {
        let overwritten = NumberBoxValidationMode::InvalidInputOverwritten;
        assert_eq!(step_value(10.0, 1.0, 0.0, 10.0, true, overwritten), 0.0);
        assert_eq!(step_value(0.0, -1.0, 0.0, 10.0, true, overwritten), 10.0);
        assert_eq!(step_value(5.0, 1.0, 0.0, 10.0, true, overwritten), 6.0);
        // One step past a bound lands on the other bound, however large it is.
        assert_eq!(step_value(9.0, 5.0, 0.0, 10.0, true, overwritten), 0.0);
    }

    #[test]
    fn the_disabled_validation_mode_does_not_clamp_steps() {
        let disabled = NumberBoxValidationMode::Disabled;
        assert_eq!(step_value(9.5, 1.0, 0.0, 10.0, false, disabled), 10.5);
        assert_eq!(step_value(0.5, -1.0, 0.0, 10.0, false, disabled), -0.5);
        assert_eq!(step_value(10.0, 1.0, 0.0, 10.0, true, disabled), 0.0);
        assert_eq!(step_value(0.0, -1.0, 0.0, 10.0, true, disabled), 10.0);
    }

    #[test]
    fn spin_buttons_are_disabled_for_missing_values_and_at_the_ends() {
        let overwritten = NumberBoxValidationMode::InvalidInputOverwritten;
        let disabled = NumberBoxValidationMode::Disabled;
        assert!(!can_step(f64::NAN, true, 0.0, 10.0, false, overwritten));
        assert!(!can_step(f64::NAN, false, 0.0, 10.0, false, overwritten));
        assert!(can_step(5.0, true, 0.0, 10.0, false, overwritten));
        assert!(can_step(5.0, false, 0.0, 10.0, false, overwritten));
        assert!(!can_step(10.0, true, 0.0, 10.0, false, overwritten));
        assert!(can_step(10.0, false, 0.0, 10.0, false, overwritten));
        assert!(can_step(0.0, true, 0.0, 10.0, false, overwritten));
        assert!(!can_step(0.0, false, 0.0, 10.0, false, overwritten));
        assert!(can_step(10.0, true, 0.0, 10.0, true, overwritten));
        assert!(can_step(10.0, false, 0.0, 10.0, true, overwritten));
        // With the caller validating, WinUI keeps both buttons enabled.
        assert!(can_step(10.0, true, 0.0, 10.0, false, disabled));
        assert!(can_step(0.0, false, 0.0, 10.0, false, disabled));
        // A crossed or missing bound is normalised by `bounds`.
        assert!(!can_step(10.0, true, 10.0, 0.0, false, overwritten));
        assert!(can_step(10.0, false, 10.0, 0.0, false, overwritten));
    }

    #[test]
    fn accessibility_range_converts_to_f32_without_infinity() {
        assert_eq!(to_f32(-f64::MAX), f32::MIN);
        assert_eq!(to_f32(f64::MAX), f32::MAX);
        assert_eq!(to_f32(2.5), 2.5);
        assert_eq!(to_f32(f64::NAN), 0.0);
    }
}
