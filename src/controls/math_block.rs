//! A formula set on its own: the formula equivalent of `TextBlock`, built on
//! the [`math`](crate::math) pipeline.
//!
//! WinUI 3 has no `MathBlock` control; the Windows math renderer is internal
//! to `RichEditBox`. This control is therefore this library's own extension:
//! the same layout and drawing the rich editor's formula nodes use, exposed
//! for text without an editor. It has no animation of its own — a formula is
//! typeset, not transitioned — and switching the theme recolours it without
//! re-laying it out (TeX black is painted as `currentColor`).

use nsh_core::prelude::*;

use crate::math::element as math_element;
use crate::math::{MathDisplayMode, MathExpression, sanitized_size};
use crate::theme::FluentTheme;

/// Where a block formula sits across its slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MathAlignment {
    /// Against the leading edge (the default for inline formulas, where the
    /// slot is the formula's own width).
    #[default]
    Start,
    /// Centred in the slot, as WinUI centres a display formula.
    Center,
    /// Against the trailing edge.
    End,
}

/// The settings of a [`fluent_math_block`].
#[derive(Clone, Copy, Debug)]
pub struct MathBlockSettings {
    /// Font size in DIPs, the size one em of the formula is drawn at.
    /// Reactive.
    pub font_size: Prop<f32>,
    /// `Foreground`, overriding the theme's text colour. Reactive.
    pub foreground: Option<Prop<AdaptiveColor>>,
    /// Where the formula sits in its slot.
    pub alignment: MathAlignment,
}

impl Default for MathBlockSettings {
    fn default() -> Self {
        Self {
            font_size: Prop::new(16.0),
            foreground: None,
            alignment: MathAlignment::Start,
        }
    }
}

impl MathBlockSettings {
    /// The default settings: an empty inline formula at 16 DIP.
    pub fn new() -> Self {
        Self::default()
    }

    /// The size one em of the formula is drawn at, in DIPs. Reactive.
    pub fn font_size(mut self, size: impl Into<Prop<f32>>) -> Self {
        self.font_size = size.into();
        self
    }

    /// `Foreground`, overriding the theme's text colour. Reactive.
    pub fn foreground(mut self, color: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.foreground = Some(color.into());
        self
    }

    /// Where the formula sits in its slot.
    pub fn alignment(mut self, alignment: MathAlignment) -> Self {
        self.alignment = alignment;
        self
    }
}

/// A formula, set inline or on its own at a font size.
///
/// The formula is measured, laid out and drawn by [`crate::math`]: the box it
/// takes is the layout's real width and height, and the glyphs are the KaTeX
/// math fonts' outlines, so the digits, operators, rules, radicals and
/// stretchy delimiters keep their proportions at every size.
///
/// The element has a transparent background and paints in the inherited text
/// colour: TeX's default black becomes the theme's foreground, while an
/// explicit `\color{...}` keeps its colour.
///
/// A source that does not parse keeps its text: the element falls back to the
/// source as text, marks itself for assistive technologies with why, and does
/// not affect the layout around it.
///
/// ```ignore
/// use fluent_nsh::controls::{MathBlockSettings, fluent_math_block};
/// use fluent_nsh::math::{MathDisplayMode, MathExpression};
///
/// let formula = fluent_math_block(
///     MathExpression::new(r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}")
///         .display_mode(MathDisplayMode::Block),
///     MathBlockSettings::new().font_size(20.0).alignment(MathAlignment::Center),
/// );
/// ```
pub fn fluent_math_block(
    expression: impl Into<Prop<MathExpression>>,
    settings: MathBlockSettings,
) -> impl Element + Styled {
    let expression = expression.into();
    let MathBlockSettings {
        font_size,
        foreground,
        alignment,
    } = settings;
    let palette = FluentTheme::current().palette();

    // Everything the layout depends on is read inside `dynamic`, including
    // the display mode: switching a reactive expression between inline and
    // block has to re-make the wrapper, not just the drawing.
    let body = dynamic(move || {
        let current = expression.get();
        let size = sanitized_size(font_size.get());
        let color = match foreground {
            Some(color) => color.get(),
            None => palette.ink,
        };
        let formula = math_element::formula(&current, size, Some(color));
        if current.mode() == MathDisplayMode::Block {
            let row = view().flex().flex_row().w_full();
            let row = match alignment {
                MathAlignment::Start => row.justify_start(),
                MathAlignment::Center => row.justify_center(),
                MathAlignment::End => row.justify_end(),
            };
            row.child(formula).into_element()
        } else {
            view().flex_none().child(formula).into_element()
        }
    });

    view().flex_none().child(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::element::Runtime;

    fn with_runtime<T>(f: impl FnOnce() -> T) -> T {
        let runtime = Runtime::default();
        let _entered = runtime.enter();
        f()
    }

    #[test]
    fn defaults_are_an_empty_inline_formula_at_sixteen() {
        with_runtime(|| {
            let settings = MathBlockSettings::new();
            assert_eq!(settings.font_size.get_untracked(), 16.0);
            assert!(settings.foreground.is_none());
            assert_eq!(settings.alignment, MathAlignment::Start);
        });
    }

    #[test]
    fn builders_store_their_properties() {
        with_runtime(|| {
            let color = AdaptiveColor::rgb(0x102030, 0xe0e0e0);
            let settings = MathBlockSettings::new()
                .font_size(24.0)
                .foreground(color)
                .alignment(MathAlignment::Center);
            assert_eq!(settings.font_size.get_untracked(), 24.0);
            assert_eq!(settings.foreground.unwrap().get_untracked(), color);
            assert_eq!(settings.alignment, MathAlignment::Center);
        });
    }

    #[test]
    fn an_empty_or_bad_formula_still_builds_a_control() {
        with_runtime(|| {
            for source in ["", "   ", "\\frac{a}", "\\notacommand{x}"] {
                let _control = fluent_math_block(
                    MathExpression::new(source.to_owned()),
                    MathBlockSettings::new(),
                );
            }
        });
    }
}
