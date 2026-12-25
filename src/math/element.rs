//! One formula as an element: the drawing the plain control, the rich text
//! block and the editor's formula nodes all use.
//!
//! The element is the layout's real box, vertically centred on the math axis
//! and painted in the text colour it inherits, so text around it and the theme
//! recolour it without re-laying it out.

use nsh_core::prelude::*;

use super::{MathError, MathExpression, place};

/// A formula as an element at `size` DIPs.
///
/// `color` overrides the inherited text colour; `None` keeps whatever the
/// surrounding text uses, which is what a formula in a paragraph wants.
///
/// A source that does not lay out falls back to its own text with the reason
/// as the element's description, so the document content is never lost.
pub(crate) fn formula(
    expression: &MathExpression,
    size: f32,
    color: Option<AdaptiveColor>,
) -> AnyElement {
    match place(expression, size) {
        Ok(placed) => {
            let mut element = canvas(placed.painter)
                .w(px(placed.width))
                .h(px(placed.height))
                .flex_none()
                .align_middle()
                .label(expression.plain_text())
                .copy_text(expression.source().to_owned())
                .role(AccessibilityRole::Text);
            if let Some(color) = color {
                element = element.text_color(color);
            }
            element.into_element()
        }
        Err(error) => fallback(expression, &error, color),
    }
}

/// A formula that did not lay out: its source as text, with the reason as its
/// accessible description. The source is the document either way.
fn fallback(
    expression: &MathExpression,
    error: &MathError,
    color: Option<AdaptiveColor>,
) -> AnyElement {
    let source = if expression.trimmed().is_empty() {
        String::from("(empty formula)")
    } else {
        expression.source().to_owned()
    };
    let mut element = text(source)
        .flex_none()
        .label(expression.plain_text())
        .accessibility_description(format!("{}: {}", error, expression.source()))
        .role(AccessibilityRole::Text);
    if let Some(color) = color {
        element = element.text_color(color);
    }
    element.into_element()
}
