//! Parsing a formula and laying it out, in ems.
//!
//! RaTeX (the KaTeX parser, layout and fonts, in Rust) turns the source into a
//! [`DisplayList`]: absolute drawing commands in ems from the formula top left,
//! measuring the formula by its width, its height above the baseline and its
//! depth below it. Nothing here touches a canvas or a theme, so the same layout
//! serves the canvas renderer at any size and colour.

use ratex_layout::{LayoutOptions, layout, to_display_list, validate_layout};
use ratex_types::{Color as TexColor, DisplayList, MathStyle};

use super::error::MathError;
use super::expression::{MAX_EXPRESSION_LEN, MathDisplayMode, MathExpression, MathSyntax};

/// How far the math axis sits above the baseline, in ems (TeX axis height,
/// KaTeX 0.25): the middle of an inline formula.
pub const MATH_AXIS: f64 = 0.25;

/// Room left above and below a formula box, in ems. The KaTeX metrics leave
/// out how far round glyphs like `0` and `6` overshoot the baseline and the
/// cap height, and a canvas clips what leaves it.
pub const OVERSHOOT: f64 = 0.05;

/// A formula laid out: the RaTeX display list in ems, with the metrics a
/// caller places it by.
#[derive(Clone, Debug)]
pub struct MathLayout {
    /// The drawing commands, in ems from the box top left.
    pub list: DisplayList,
    /// The box, in ems: how wide the formula draws.
    pub width: f64,
    /// The box above the baseline, in ems (the padding of [`top`](Self::top)
    /// included).
    pub above: f64,
    /// The box below the baseline, in ems.
    pub below: f64,
    /// Where the formula own top is inside the box, in ems: what the
    /// drawing commands are offset down by.
    pub top: f64,
    /// Where the box baseline is, in ems below its top (`above`).
    pub baseline: f64,
    /// Whether it was set in display style.
    pub display: bool,
}

impl MathLayout {
    /// The box height, in ems (`above + below`).
    pub fn height(&self) -> f64 {
        self.above + self.below
    }

    /// The box at `size` points per em: its width and height in points.
    pub fn size_at(&self, size: f32) -> (f32, f32) {
        (self.width as f32 * size, self.height() as f32 * size)
    }

    /// The box width in points, at `size` points per em.
    pub fn width_at(&self, size: f32) -> f32 {
        self.width as f32 * size
    }

    /// The box height in points, at `size` points per em.
    pub fn height_at(&self, size: f32) -> f32 {
        self.height() as f32 * size
    }

    /// How far the baseline is below the box top, in points.
    pub fn baseline_at(&self, size: f32) -> f32 {
        self.baseline as f32 * size
    }

    /// Where the formula own top is below the box top, in points: the
    /// offset its drawing commands are placed at.
    pub fn top_at(&self, size: f32) -> f32 {
        self.top as f32 * size
    }
}

/// Parses and lays out `expression` in `mode`.
pub fn typeset(
    expression: &MathExpression,
    mode: MathDisplayMode,
) -> Result<MathLayout, MathError> {
    // A formula written in UnicodeMath or MathML is laid out from its LaTeX
    // form: the document keeps the source it was typed in, the typesetter
    // reads the one syntax it parses.
    if expression.math_syntax() != MathSyntax::Latex {
        let resolved = expression.resolved()?;
        return typeset(&resolved, mode);
    }
    let source = expression.trimmed();
    if source.is_empty() {
        return Err(MathError::Empty);
    }
    let len = source.len();
    if len > MAX_EXPRESSION_LEN {
        return Err(MathError::TooLong {
            len,
            max: MAX_EXPRESSION_LEN,
        });
    }
    let nodes =
        ratex_parser::parse(source).map_err(|error| MathError::Syntax(error.to_string()))?;
    let display = mode == MathDisplayMode::Block;
    let options = LayoutOptions {
        style: if display {
            MathStyle::Display
        } else {
            MathStyle::Text
        },
        color: TexColor::BLACK,
        ..LayoutOptions::default()
    };
    let root = layout(&nodes, &options);
    validate_layout(&root).map_err(MathError::Layout)?;
    let list = to_display_list(&root);
    if !(list.width.is_finite() && list.height.is_finite() && list.depth.is_finite()) {
        return Err(MathError::Layout(String::from("the size is not finite")));
    }
    Ok(place(list, display))
}

/// The box around a display list: the metrics a caller places it by.
fn place(list: DisplayList, display: bool) -> MathLayout {
    let (above, below) = if display {
        (list.height + OVERSHOOT, list.depth + OVERSHOOT)
    } else {
        // An inline box is padded so that its middle is the math axis, which
        // the control then puts on the line middle.
        let half = (list.height - MATH_AXIS).max(list.depth + MATH_AXIS) + OVERSHOOT;
        (half + MATH_AXIS, half - MATH_AXIS)
    };
    MathLayout {
        width: list.width,
        above,
        below,
        top: above - list.height,
        baseline: above,
        display,
        list,
    }
}

/// Where a formula of `layout` sits in a line whose font has `x_height`, in
/// ems: how far its baseline is above the line baseline (positive means the
/// formula is raised). This is CSS `vertical-align: middle`, which puts the
/// box middle half an x height above the baseline: the rule NSH
/// `align_middle` applies to an inline attachment.
pub fn inline_ascent(layout: &MathLayout, x_height: f64) -> f64 {
    layout.height() / 2.0 - x_height / 2.0
}

/// The baseline shift an inline formula needs in a line with `x_height`, in
/// points: [`inline_ascent`] negated, since NSH stands the attachment bottom
/// edge on the baseline.
pub fn inline_baseline_shift(layout: &MathLayout, x_height: f64, size: f32) -> f32 {
    (layout.height() - inline_ascent(layout, x_height)) as f32 * size
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::test_sources::{
        BRACED, MISSING_ARGUMENT, NOT_A_COMMAND, OPEN_MATRIX, REQUIRED, SQRT_OPEN,
    };

    fn latex(source: &str) -> MathExpression {
        MathExpression::new(source.to_owned())
    }

    #[test]
    fn every_required_formula_lays_out() {
        // The formulas the component docs promise to render.
        for source in REQUIRED {
            let layout = typeset(&latex(source), MathDisplayMode::Block)
                .unwrap_or_else(|error| panic!("{source}: {error}"));
            assert!(layout.width > 0.0, "{source}");
            assert!(layout.height() > 0.0, "{source}");
            assert!(!layout.list.items.is_empty(), "{source}");
            assert!(layout.above > 0.0 && layout.below > 0.0, "{source}");
            assert!(
                layout.baseline.is_finite() && layout.baseline > 0.0,
                "{source}"
            );
        }
    }

    #[test]
    fn inline_and_display_differ_in_height() {
        let expression = latex(REQUIRED[8]);
        let inline = typeset(&expression, MathDisplayMode::Inline).unwrap();
        let block = typeset(&expression, MathDisplayMode::Block).unwrap();
        assert!(!inline.display && block.display);
        assert!(block.above > inline.above);
        assert!(block.width > 0.0 && inline.width > 0.0);
    }

    #[test]
    fn the_box_holds_the_formula() {
        let layout = typeset(&latex(REQUIRED[3]), MathDisplayMode::Block).unwrap();
        assert!(layout.top >= 0.0);
        assert!(layout.top + layout.list.height <= layout.above + 1e-6);
        assert!(layout.list.depth <= layout.below + 1e-6);
    }

    #[test]
    fn sizes_scale_with_the_font_size() {
        let layout = typeset(&latex(REQUIRED[0]), MathDisplayMode::Block).unwrap();
        let (w14, h14) = layout.size_at(14.0);
        let (w28, h28) = layout.size_at(28.0);
        assert!((w28 - 2.0 * w14).abs() < 1e-3);
        assert!((h28 - 2.0 * h14).abs() < 1e-3);
        assert!(layout.baseline_at(14.0) > 0.0);
    }

    #[test]
    fn bad_formulas_fail_without_panicking() {
        for source in [
            "",
            "   ",
            MISSING_ARGUMENT,
            "{a",
            NOT_A_COMMAND,
            OPEN_MATRIX,
        ] {
            assert!(
                typeset(&latex(source), MathDisplayMode::Inline).is_err(),
                "{source:?}"
            );
        }
        assert!(matches!(
            typeset(&latex(""), MathDisplayMode::Inline),
            Err(MathError::Empty)
        ));
    }

    #[test]
    fn deep_nesting_is_refused_not_crashed() {
        let deep = format!("{}{}", SQRT_OPEN.repeat(200), "}".repeat(200));
        assert!(typeset(&latex(&deep), MathDisplayMode::Block).is_err());
    }

    #[test]
    fn an_over_long_expression_is_refused() {
        let long = "x".repeat(MAX_EXPRESSION_LEN + 1);
        assert!(matches!(
            typeset(&latex(&long), MathDisplayMode::Inline),
            Err(MathError::TooLong { .. })
        ));
    }

    #[test]
    fn an_inline_formula_is_raised_above_a_short_x_height() {
        let layout = typeset(&latex(BRACED), MathDisplayMode::Inline).unwrap();
        let ascent = inline_ascent(&layout, 0.5);
        assert!(ascent.is_finite());
        assert!(ascent > -layout.height() && ascent < layout.height());
        let shift = inline_baseline_shift(&layout, 0.5, 20.0);
        assert!(shift.is_finite() && shift >= 0.0);
    }
}
