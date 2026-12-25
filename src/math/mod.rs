//! Math typesetting: a formula source, its layout, and its drawing.
//!
//! The pipeline is three steps that do not depend on each other:
//!
//! 1. [`MathExpression`] holds the source, the syntax it is written in and
//!    whether it is set inline or on its own. It is the document.
//! 2. [`typeset`] parses the source with RaTeX (KaTeX&#39;s parser, layout and
//!    metrics) and returns a [`MathLayout`]: the drawing commands in ems plus
//!    the width, the height above the baseline and the depth below it.
//! 3. [`draw`] turns the layout into an NSH canvas [`Painter`]
//!    at a font size, and the KaTeX fonts are decoded once per process.
//!
//! Layout and drawing are cached by the expression and the size, so
//! a document that repaints does not re-parse its formulas. Colour is not part
//! of either key: TeX black is painted as `currentColor`, so the theme recolours
//! a formula without re-laying it out.
//!
//! The controls are built on this module, not the other way round:
//! [`fluent_math_block`](crate::controls::fluent_math_block) shows one formula,
//! [`fluent_rich_text_block`](crate::controls::fluent_rich_text_block) mixes
//! formulas into text, and [`RichEditBox`](crate::controls::fluent_rich_edit_box)
//! stores them as document nodes. Nothing here knows about selection, undo or
//! the theme, so the engine can be replaced without touching their public
//! APIs.

use nsh_core::prelude::Painter;

mod ast;
mod cache;
mod convert;
mod editor;
pub(crate) mod element;
mod error;
mod expression;
mod fonts;
mod latex;
mod layout;
mod mathml;
mod node;
mod renderer;
mod unicode_math;

pub use self::ast::{MathAccent, MathNode, MathVariant};
pub use self::cache::{
    MATH_CACHE_CAPACITY, clear_math_cache, math_layout_cache_len, math_paint_cache_len,
};
pub use self::convert::{MathInput, MathInputSyntax, read_math_input, write_math_input};
pub use self::editor::{
    DelimiterKind, ItemParent, MathCaretStop, MathGeometry, MathMove, MathNodeBounds, MathPosition,
    MathRect, MathSelection, MathSlotGeometry, MathStep, Resolved, StructureKind, WrapKind,
    caret_positions, child_at, classify_text, delete_backward, delete_forward, extend, extend_by,
    extract_selection, formula_source, hit, hit_slot_at, home, horizontal, insert_structure,
    insert_text, is_leaf, is_legal, item_units, leaf_text, leave, matrix_add_column,
    matrix_add_row, matrix_delete_column, matrix_delete_row, nearest_hit, next_slot,
    normalize_position, order_index, ordered_selection, parent_item, paste_ast, reading_order,
    relinearize, resolve, script_base, slot_at, slot_items, slot_node, slot_units, split_at_unit,
    step, step_target, steps_into, stop_in_slot, units_of, validate_positions, vertical,
    wrap_previous,
};
pub use self::error::MathError;
pub use self::expression::{MAX_EXPRESSION_LEN, MathDisplayMode, MathExpression, MathSyntax};
pub use self::fonts::{math_font_loaded, math_fonts_loaded};
pub use self::latex::{ast_from_latex, latex_from_ast};
pub use self::layout::{
    MATH_AXIS, MathLayout, OVERSHOOT, inline_ascent, inline_baseline_shift, typeset,
};
pub use self::mathml::{
    MATHML_NAMESPACE, MAX_MATHML_LEN, MathMlDocument, ast_from_mathml, mathml_from_ast,
};
pub use self::node::{
    ATTR_DISPLAY, ATTR_SOURCE, ATTR_SYNTAX, ATTR_VERSION, MATH_BLOCK_TYPE, MATH_INLINE_TYPE,
    MATH_NODE_VERSION, expression_of, is_math_node, math_node, math_schema,
};
pub use self::renderer::draw;
pub use self::unicode_math::{MAX_UNICODE_MATH_LEN, ast_from_unicode_math, unicode_math_from_ast};

/// The box `expression` takes at `size` DIPs per em: its width and height in
/// DIPs, from the same layout the controls draw. Errors when the source does
/// not parse, which is what a live preview reports.
pub fn math_size(expression: &MathExpression, size: f32) -> Result<(f32, f32), MathError> {
    let placed = place(expression, size)?;
    Ok((placed.width, placed.height))
}

/// The largest box a control gives a formula, in DIPs. Past it the source
/// is shown as text instead: a formula asking for a canvas no screen can
/// hold is a mistake, not a formula.
pub(crate) const MAX_PLACED_SIZE: f32 = 100_000.0;

/// A font size a control can draw at, with a zero, negative or non-finite
/// one replaced by the default.
pub(crate) fn sanitized_size(size: f32) -> f32 {
    const DEFAULT: f32 = 16.0;
    if size.is_finite() && size > 0.0 {
        size
    } else {
        DEFAULT
    }
}

/// One formula as a control places it: the box it takes at a font size, and
/// its drawing.
pub(crate) struct Placed {
    /// Width in DIPs.
    pub width: f32,
    /// Height in DIPs, from the box top to its bottom.
    pub height: f32,
    /// The drawing, cached by the expression and the size.
    pub painter: Painter,
}

/// `expression` placed at `size` DIPs per em: the box it needs and its
/// drawing, from the cache when it is there.
pub(crate) fn place(expression: &MathExpression, size: f32) -> Result<Placed, MathError> {
    let size = sanitized_size(size);
    let (layout, painter) = cache::paint(expression, size)?;
    let (width, height) = layout.size_at(size);
    if !width.is_finite()
        || !height.is_finite()
        || width > MAX_PLACED_SIZE
        || height > MAX_PLACED_SIZE
    {
        return Err(MathError::Layout(format!(
            "a {width:.0} by {height:.0} point box is past what a formula may ask for"
        )));
    }
    Ok(Placed {
        width,
        height,
        painter: (*painter).clone(),
    })
}

#[cfg(test)]
mod test_sources {
    /// The formulas this component promises to set: powers, fractions, nested
    /// fractions, radicals and roots, scripts, Greek, sums, integrals, limits,
    /// the quadratic formula and a matrix.
    pub const REQUIRED: [&str; 15] = [
        "E = mc^2",
        "x^2 + y^2 = z^2",
        "\\frac{a}{b}",
        "\\frac{1}{1 + \\frac{1}{x}}",
        "\\sqrt{x^2 + y^2}",
        "\\sqrt[3]{x}",
        "x_{i}^{2}",
        "\\alpha + \\beta = \\gamma",
        "\\sum_{i=1}^{n} i",
        "\\int_{0}^{1} x^2 \\, dx",
        "\\lim_{x \\to 0} \\frac{\\sin x}{x}",
        "\\frac{-b \\pm \\sqrt{b^2 - 4ac}}{2a}",
        "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
        "\\frac{1}{2}",
        "\\frac{a+b}{c+d}",
    ];
}
