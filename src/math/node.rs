//! Formulas as document nodes: the two node types, their attributes, and the
//! conversion between a node and the expression it stores.
//!
//! A formula in a document is a node, not a picture: its attributes hold the
//! source a person typed, the syntax it is written in, how it is set and the
//! version of this attribute layout. Every other form (a layout, a canvas) is
//! derived from the source and can be rebuilt, so a saved document never
//! depends on pixels.

use nsh_base::rich_editor::{
    extensions::starter,
    model::{
        AttrSpec, AttrType, Attrs, DomOutputSpec, Fragment, Node, NodeSpec, ParseRule, Schema,
        TextRender, attr_value_text,
    },
};
use serde_json::Value;

use super::expression::{MathDisplayMode, MathExpression, MathSyntax};

/// The inline formula node type: a formula in the flow of a line.
pub const MATH_INLINE_TYPE: &str = "mathInline";
/// The block formula node type: a formula between paragraphs.
pub const MATH_BLOCK_TYPE: &str = "mathBlock";

/// The attribute holding the source as written (`\\frac{a}{b}`).
pub const ATTR_SOURCE: &str = "source";
/// The attribute naming the syntax the source is written in (`latex`).
pub const ATTR_SYNTAX: &str = "syntax";
/// The attribute naming how the formula is set (`inline` or `block`).
pub const ATTR_DISPLAY: &str = "display";
/// The attribute holding the version of this attribute layout.
pub const ATTR_VERSION: &str = "version";
/// The attribute layout this version writes.
pub const MATH_NODE_VERSION: u64 = 1;

/// Whether `node` is one of the formula nodes.
pub fn is_math_node(node: &Node) -> bool {
    matches!(node.ty().name(), MATH_INLINE_TYPE | MATH_BLOCK_TYPE)
}

/// The formula `node` stores, or none when it is not a formula node.
///
/// A node from an older or newer version still reads: the attributes that are
/// there are used, the ones that are missing take the defaults of the type
/// (`latex`, and the mode its node type stands for).
pub fn expression_of(node: &Node) -> Option<MathExpression> {
    if !is_math_node(node) {
        return None;
    }
    let attrs = node.attrs();
    let source = attrs.get(ATTR_SOURCE).and_then(attr_value_text)?;
    let syntax = attrs
        .get(ATTR_SYNTAX)
        .and_then(attr_value_text)
        .and_then(|name| MathSyntax::parse_name(&name))
        .unwrap_or_default();
    let display = attrs
        .get(ATTR_DISPLAY)
        .and_then(attr_value_text)
        .and_then(|name| MathDisplayMode::parse_name(&name))
        .unwrap_or_else(|| mode_of(node));
    Some(
        MathExpression::new(source)
            .syntax(syntax)
            .display_mode(display),
    )
}

/// The mode a node type stands for. A block node is a display formula even
/// when its attributes do not say so.
fn mode_of(node: &Node) -> MathDisplayMode {
    if node.ty().name() == MATH_BLOCK_TYPE {
        MathDisplayMode::Block
    } else {
        MathDisplayMode::Inline
    }
}

/// A node holding `expression`, of the type its mode names, in `schema`;
/// none when the schema has no such type.
pub fn math_node(schema: &Schema, expression: &MathExpression) -> Option<Node> {
    let ty = schema.node_type(if expression.mode().is_block() {
        MATH_BLOCK_TYPE
    } else {
        MATH_INLINE_TYPE
    })?;
    let mut attrs = Attrs::new();
    attrs.insert(ATTR_SOURCE.to_owned(), Value::from(expression.source()));
    attrs.insert(
        ATTR_SYNTAX.to_owned(),
        Value::from(expression.math_syntax().as_str()),
    );
    attrs.insert(
        ATTR_DISPLAY.to_owned(),
        Value::from(expression.mode().as_str()),
    );
    attrs.insert(ATTR_VERSION.to_owned(), Value::from(MATH_NODE_VERSION));
    ty.create(Some(attrs), Fragment::empty(), Vec::new()).ok()
}

/// The starter schema plus the two formula node types.
///
/// Everything the starter schema has (paragraphs, headings, quotes, lists,
/// code, rules, images, marks) keeps working; formulas are added beside them.
pub fn math_schema() -> Schema {
    let mut spec = starter::schema_spec();
    spec.nodes
        .push((MATH_INLINE_TYPE.to_owned(), inline_spec()));
    spec.nodes.push((MATH_BLOCK_TYPE.to_owned(), block_spec()));
    Schema::new(spec).expect("the starter schema with the formula node types is valid")
}

fn attr_string(default: &str) -> AttrSpec {
    let mut spec = AttrSpec::default();
    spec.default = Some(Value::from(default));
    spec.validate = Some(AttrType::String);
    spec
}

fn version_attr() -> AttrSpec {
    let mut spec = AttrSpec::default();
    spec.default = Some(Value::from(MATH_NODE_VERSION));
    spec.validate = Some(AttrType::Number);
    spec
}

fn attrs() -> Vec<(String, AttrSpec)> {
    vec![
        (ATTR_SOURCE.to_owned(), attr_string("")),
        (
            ATTR_SYNTAX.to_owned(),
            attr_string(MathSyntax::Latex.as_str()),
        ),
        (
            ATTR_DISPLAY.to_owned(),
            attr_string(MathDisplayMode::Inline.as_str()),
        ),
        (ATTR_VERSION.to_owned(), version_attr()),
    ]
}

fn render_text() -> Option<TextRender> {
    Some(TextRender::new(|node| {
        expression_of(node)
            .map(|expression| expression.plain_text())
            .unwrap_or_default()
    }))
}

/// The inline formula type: an inline atom in the flow of a paragraph.
///
/// It takes no marks and no content; the editor selects it whole, so typing
/// never lands inside it.
fn inline_spec() -> NodeSpec {
    let mut spec = NodeSpec::default();
    spec.group = Some("inline".to_owned());
    spec.inline = true;
    spec.atom = true;
    spec.selectable = true;
    spec.marks = Some(String::new());
    spec.attrs = attrs();
    spec.to_dom = Some(
        DomOutputSpec::tag("span")
            .attr_of("data-tex", ATTR_SOURCE)
            .attr_of("data-syntax", ATTR_SYNTAX)
            .attr_of("data-display", ATTR_DISPLAY),
    );
    spec.parse_dom = vec![ParseRule::tag("span[data-tex]").with_get_attrs(inline_attrs)];
    spec.render_text = render_text();
    spec
}

/// The block formula type: a leaf block between paragraphs.
fn block_spec() -> NodeSpec {
    let mut spec = NodeSpec::default();
    spec.group = Some("block".to_owned());
    spec.atom = true;
    spec.selectable = true;
    spec.attrs = attrs();
    spec.to_dom = Some(
        DomOutputSpec::tag("div")
            .attr_of("data-tex", ATTR_SOURCE)
            .attr_of("data-syntax", ATTR_SYNTAX)
            .attr_of("data-display", ATTR_DISPLAY),
    );
    spec.parse_dom = vec![ParseRule::tag("div[data-tex]").with_get_attrs(block_attrs)];
    spec.render_text = render_text();
    spec
}

fn inline_attrs(input: nsh_base::rich_editor::model::RuleInput<'_>) -> Option<Attrs> {
    dom_attrs(input, MATH_INLINE_TYPE)
}

fn block_attrs(input: nsh_base::rich_editor::model::RuleInput<'_>) -> Option<Attrs> {
    dom_attrs(input, MATH_BLOCK_TYPE)
}

/// The attributes of a formula element: its `data-tex` source, and the
/// syntax and display it names. The version is this one.
fn dom_attrs(input: nsh_base::rich_editor::model::RuleInput<'_>, kind: &str) -> Option<Attrs> {
    let element = input.element()?;
    let source = element.attr("data-tex")?;
    let mut attrs = Attrs::new();
    attrs.insert(ATTR_SOURCE.to_owned(), Value::from(source));
    attrs.insert(
        ATTR_SYNTAX.to_owned(),
        Value::from(
            element
                .attr("data-syntax")
                .unwrap_or(MathSyntax::Latex.as_str()),
        ),
    );
    attrs.insert(
        ATTR_DISPLAY.to_owned(),
        Value::from(
            element
                .attr("data-display")
                .unwrap_or(if kind == MATH_BLOCK_TYPE {
                    MathDisplayMode::Block.as_str()
                } else {
                    MathDisplayMode::Inline.as_str()
                }),
        ),
    );
    attrs.insert(ATTR_VERSION.to_owned(), Value::from(MATH_NODE_VERSION));
    Some(attrs)
}

#[cfg(test)]
mod tests {
    use nsh_base::rich_editor::formats::slice_to_text;
    use nsh_base::rich_editor::model::Slice;

    use super::*;

    #[test]
    fn the_schema_keeps_the_starter_nodes_and_adds_the_formulas() {
        let schema = math_schema();
        assert!(schema.node_type("paragraph").is_some());
        assert!(schema.node_type(MATH_INLINE_TYPE).is_some());
        assert!(schema.node_type(MATH_BLOCK_TYPE).is_some());
        let inline = schema.node_type(MATH_INLINE_TYPE).unwrap();
        assert!(inline.is_inline());
        assert!(inline.is_atom());
        assert!(inline.spec().selectable);
        let block = schema.node_type(MATH_BLOCK_TYPE).unwrap();
        assert!(block.is_block());
        assert!(!block.is_inline());
    }

    #[test]
    fn an_expression_round_trips_through_a_node() {
        let schema = math_schema();
        for expression in [
            MathExpression::new("E = mc^2"),
            MathExpression::new(r"\frac{a}{b}").display_mode(MathDisplayMode::Block),
        ] {
            let node = math_node(&schema, &expression).expect("the schema has the type");
            assert!(is_math_node(&node));
            assert_eq!(expression_of(&node), Some(expression.clone()));
            assert_eq!(
                node.attrs().get(ATTR_VERSION).and_then(Value::as_u64),
                Some(MATH_NODE_VERSION)
            );
        }
    }

    #[test]
    fn the_source_survives_a_missing_or_old_version() {
        let schema = math_schema();
        let expression = MathExpression::new(r"\sqrt{x}");
        let node = math_node(&schema, &expression).unwrap();
        let mut attrs = node.attrs().clone();
        attrs.remove(ATTR_VERSION);
        attrs.remove(ATTR_SYNTAX);
        attrs.remove(ATTR_DISPLAY);
        let ty = schema.node_type(MATH_INLINE_TYPE).unwrap();
        let older = ty
            .create(Some(attrs), Fragment::empty(), Vec::new())
            .unwrap();
        let read = expression_of(&older).expect("it is still a formula");
        assert_eq!(read.source(), r"\sqrt{x}");
        assert_eq!(read.math_syntax(), MathSyntax::Latex);
        assert_eq!(read.mode(), MathDisplayMode::Inline);
    }

    #[test]
    fn plain_text_export_keeps_the_source() {
        let schema = math_schema();
        let expression = MathExpression::new("x^2");
        let formula = math_node(&schema, &expression).unwrap();
        let text = schema.text("Area ", Vec::new());
        let paragraph = schema
            .node(
                "paragraph",
                None,
                Fragment::from(vec![text, formula]),
                Vec::new(),
            )
            .unwrap();
        let doc = schema
            .node("doc", None, Fragment::from(vec![paragraph]), Vec::new())
            .unwrap();
        let saved = slice_to_text(&Slice::new(doc.content().clone(), 0, 0));
        assert_eq!(saved, "Area $x^2$");
    }

    #[test]
    fn a_non_formula_node_has_no_expression() {
        let schema = math_schema();
        let paragraph = schema
            .node("paragraph", None, Fragment::empty(), Vec::new())
            .unwrap();
        assert!(expression_of(&paragraph).is_none());
        assert!(!is_math_node(&paragraph));
    }
}
