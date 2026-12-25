//! Parsing a formula and laying it out, in ems.
//!
//! RaTeX (the KaTeX parser, layout and fonts, in Rust) turns the source into a
//! [`DisplayList`]: absolute drawing commands in ems from the formula top left,
//! measuring the formula by its width, its height above the baseline and its
//! depth below it. Nothing here touches a canvas or a theme, so the same layout
//! serves the canvas renderer at any size and colour.
//!
//! The layout tree the list was flattened from is kept beside it: the drawing
//! only needs the list, but a caret and a hit test need to know where every
//! piece of the formula stands, and only the tree holds that.

use std::sync::Arc;

use ratex_layout::layout_box::LayoutBox;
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
    /// The tree the list was flattened from, in ems with the baseline of the
    /// formula at y = zero: what the geometry of a caret is read from.
    pub(crate) root: Option<Arc<LayoutBox>>,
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

    /// The tree this layout came out of, when it was kept.
    pub(crate) fn tree(&self) -> Option<&LayoutBox> {
        self.root.as_deref()
    }
}

/// Parses and lays out `expression` in `mode`.
pub fn typeset(
    expression: &MathExpression,
    mode: MathDisplayMode,
) -> Result<MathLayout, MathError> {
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
    let mut placed = place(list, display);
    placed.root = Some(Arc::new(root));
    Ok(placed)
}

/// The box around a display list: the metrics a caller places it by.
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
        root: None,
    }
}
