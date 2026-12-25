//! MathML in and out, through the shared structure.
//!
//! MathML is what WinUI&#39;s math mode stores and what the Gallery's
//! `GetMathML`/`SetMathML` pair exchanges, so this module is the format bridge
//! for interop. It reads presentation MathML and writes MathML Core; both sides
//! go through [`MathNode`], so MathML, UnicodeMath and LaTeX cannot drift apart.
//!
//! Reading is deliberately strict about what it understands and honest about
//! what it does not: a construct this version cannot carry is reported as
//! [`MathError::Unsupported`] instead of being silently dropped, because a
//! formula that loses half of itself is worse than one that refuses to convert.

use roxmltree::{Document, Node as XmlNode, ParsingOptions};

use crate::math::ast::{MathNode, MathVariant, fence_text};
use crate::math::error::MathError;
use crate::math::expression::MathDisplayMode;

/// The MathML namespace.
pub const MATHML_NAMESPACE: &str = "http://www.w3.org/1998/Math/MathML";

/// The longest MathML this module reads or writes, in bytes.
pub const MAX_MATHML_LEN: usize = 1_048_576;

/// The most elements a single MathML document may hold.
const MAX_MATHML_ELEMENTS: u32 = 20_000;

/// The deepest element nesting a MathML document may use. Reading walks the
/// elements recursively, so a document nested deeper is refused before any
/// conversion happens rather than risking the stack.
const MAX_MATHML_DEPTH: usize = 256;

/// A MathML document read into the shared structure, with the display mode it
/// declared (`display="block"` is block, everything else inline).
#[derive(Clone, Debug, PartialEq)]
pub struct MathMlDocument {
    /// The formula.
    pub node: MathNode,
    /// The display mode the document asked for.
    pub display: MathDisplayMode,
}

/// Read MathML into the shared structure.
pub fn ast_from_mathml(source: &str) -> Result<MathMlDocument, MathError> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(MathError::Empty);
    }
    if trimmed.len() > MAX_MATHML_LEN {
        return Err(MathError::TooLong {
            len: trimmed.len(),
            max: MAX_MATHML_LEN,
        });
    }
    let prepared = expand_named_entities(trimmed);
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_MATHML_ELEMENTS,
        entity_resolver: None,
    };
    let document = Document::parse_with_options(&prepared, options)
        .map_err(|error| MathError::Syntax(format!("cannot read the MathML: {error}")))?;
    let depth = deepest_element_depth(&document);
    if depth > MAX_MATHML_DEPTH {
        return Err(MathError::TooComplex(format!(
            "the MathML nests {depth} elements deep, over the {MAX_MATHML_DEPTH} allowed"
        )));
    }
    let root = document.root_element();
    if !is_math_element(root, "math") {
        return Err(MathError::Syntax(String::from(
            "the document does not start with a <math> element",
        )));
    }
    let display = if root.attribute("display") == Some("block") {
        MathDisplayMode::Block
    } else {
        MathDisplayMode::Inline
    };
    let node = convert_children(root)?;
    crate::math::latex::bound(&node)?;
    Ok(MathMlDocument { node, display })
}

fn deepest_element_depth(document: &Document<'_>) -> usize {
    let mut deepest = 0;
    for node in document.root().descendants() {
        if node.is_element() {
            let depth = node
                .ancestors()
                .filter(|ancestor| ancestor.is_element())
                .count();
            deepest = deepest.max(depth);
        }
    }
    deepest
}

fn is_math_element(node: XmlNode<'_, '_>, name: &str) -> bool {
    node.is_element()
        && node.tag_name().name() == name
        && matches!(node.tag_name().namespace(), Some(MATHML_NAMESPACE) | None)
}

fn elements<'a, 'i>(node: XmlNode<'a, 'i>) -> Vec<XmlNode<'a, 'i>> {
    node.children().filter(|child| child.is_element()).collect()
}

fn row_with_matrix_fences(nodes: Vec<MathNode>) -> MathNode {
    if nodes.len() == 3
        && let Some(open) = fence_char(&nodes[0])
        && let Some(close) = fence_char(&nodes[2])
        && let MathNode::Matrix {
            rows,
            open: inner_open,
            close: inner_close,
        } = &nodes[1]
        && inner_open.is_empty()
        && inner_close.is_empty()
    {
        return MathNode::Matrix {
            rows: rows.clone(),
            open: open.to_string(),
            close: close.to_string(),
        };
    }
    MathNode::row(nodes)
}

fn fence_char(node: &MathNode) -> Option<char> {
    let MathNode::Operator(text) = node else {
        return None;
    };
    let mut chars = text.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    let known = matches!(
        first,
        '(' | ')' | '[' | ']' | '{' | '}' | '|' | '‖' | '⟨' | '⟩' | '⌊' | '⌋' | '⌈' | '⌉' | '√'
    );
    known.then_some(first)
}

fn convert_children(node: XmlNode<'_, '_>) -> Result<MathNode, MathError> {
    let mut nodes = Vec::new();
    for child in elements(node) {
        nodes.push(convert_element(child)?);
    }
    Ok(row_with_matrix_fences(nodes))
}

fn convert_element(node: XmlNode<'_, '_>) -> Result<MathNode, MathError> {
    let name = node.tag_name().name();
    let variant = node
        .attribute("mathvariant")
        .and_then(MathVariant::parse_name);
    if name == "mi" && variant == Some(MathVariant::Normal) {
        let text = text_of(node);
        if crate::math::latex::is_function_name(&text) {
            return Ok(MathNode::Function(text));
        }
    }
    let styled = variant.is_some()
        || node.attribute("mathcolor").is_some()
        || node.attribute("mathbackground").is_some();
    let inner = convert_unstyled(node, name)?;
    if !styled {
        return Ok(inner);
    }
    Ok(MathNode::Style {
        variant,
        color: node.attribute("mathcolor").map(normalize_color),
        background: node.attribute("mathbackground").map(normalize_color),
        body: Box::new(inner),
    })
}

fn convert_unstyled(node: XmlNode<'_, '_>, name: &str) -> Result<MathNode, MathError> {
    match name {
        "math" | "mrow" | "mstyle" | "mpadded" | "mphantom" | "merror" | "semantics" => {
            let children = elements(node);
            if name == "semantics" {
                let kept: Vec<XmlNode<'_, '_>> = children
                    .into_iter()
                    .filter(|child| {
                        child.tag_name().name() != "annotation"
                            && child.tag_name().name() != "annotation-xml"
                    })
                    .collect();
                if let Some(first) = kept.first() {
                    return convert_element(*first);
                }
                return Ok(MathNode::Row(Vec::new()));
            }
            convert_children(node)
        }
        "mi" => {
            let text = text_of(node);
            if text.is_empty() {
                return Ok(MathNode::Row(Vec::new()));
            }
            Ok(MathNode::Identifier(text))
        }
        "mn" => Ok(MathNode::Number(text_of(node))),
        "mo" => {
            let text = text_of(node);
            if text.trim().is_empty() && !text.is_empty() {
                return Ok(MathNode::Space(0.25));
            }
            Ok(MathNode::Operator(text))
        }
        "mtext" | "ms" => Ok(MathNode::Text(text_of(node))),
        "mspace" => Ok(MathNode::Space(mspace_em(node))),
        "mfrac" => {
            let children = elements(node);
            if children.len() != 2 {
                return Err(MathError::Syntax(String::from(
                    "<mfrac> needs a numerator and a denominator",
                )));
            }
            let bar = node.attribute("linethickness") != Some("0");
            Ok(MathNode::Fraction {
                numerator: Box::new(convert_element(children[0])?),
                denominator: Box::new(convert_element(children[1])?),
                bar,
            })
        }
        "msqrt" => Ok(MathNode::Sqrt(Box::new(convert_children(node)?))),
        "mroot" => {
            let children = elements(node);
            if children.len() != 2 {
                return Err(MathError::Syntax(String::from(
                    "<mroot> needs a radicand and an index",
                )));
            }
            Ok(MathNode::Root {
                body: Box::new(convert_element(children[0])?),
                index: Box::new(convert_element(children[1])?),
            })
        }
        "msub" | "msup" | "msubsup" => {
            let expected = if name == "msubsup" { 3 } else { 2 };
            let children = exact_children(node, name, expected)?;
            let base = convert_element(children[0])?;
            let subscript = if name == "msup" {
                None
            } else {
                Some(Box::new(convert_element(children[1])?))
            };
            let superscript = if name == "msub" {
                None
            } else {
                let index = if name == "msubsup" { 2 } else { 1 };
                Some(Box::new(convert_element(children[index])?))
            };
            Ok(MathNode::Scripts {
                base: Box::new(base),
                subscript,
                superscript,
            })
        }
        "munder" | "mover" | "munderover" => {
            let expected = if name == "munderover" { 3 } else { 2 };
            let children = exact_children(node, name, expected)?;
            let base = convert_element(children[0])?;
            let under = if name == "mover" {
                None
            } else {
                Some(Box::new(convert_element(children[1])?))
            };
            let over = if name == "munder" {
                None
            } else {
                let index = if name == "munderover" { 2 } else { 1 };
                Some(Box::new(convert_element(children[index])?))
            };
            let accent = node.attribute("accent") == Some("true");
            let accent_under = node.attribute("accentunder") == Some("true");
            Ok(MathNode::UnderOver {
                base: Box::new(base),
                under,
                over,
                accent_over: accent,
                accent_under,
            })
        }
        "mtable" => Ok(MathNode::Matrix {
            rows: table_rows(node)?,
            open: String::new(),
            close: String::new(),
        }),
        "mtr" | "mlabeledtr" => Ok(MathNode::Row(Vec::new())),
        "mtd" => convert_children(node),
        "mfenced" => {
            let open = node.attribute("open").unwrap_or("(").to_owned();
            let close = node.attribute("close").unwrap_or(")").to_owned();
            // MathML 3 leaves the separators to mfenced; dropping them would
            // join 1 and 2 into 12, so each gap keeps the character it had.
            let separators: Vec<char> = match node.attribute("separators") {
                None => vec![','],
                Some(list) => list.chars().filter(|c| !c.is_whitespace()).collect(),
            };
            let children = elements(node);
            let mut body = Vec::new();
            for (index, child) in children.iter().enumerate() {
                if index > 0 && !separators.is_empty() {
                    // MathML 3 repeats the LAST separator when the list runs
                    // out; cycling would turn 8+3-2-1 into 8+3-2+1.
                    let separator = separators
                        .get(index - 1)
                        .copied()
                        .unwrap_or_else(|| separators[separators.len() - 1]);
                    body.push(MathNode::Operator(separator.to_string()));
                }
                body.push(convert_element(*child)?);
            }
            Ok(MathNode::Delimited {
                open,
                close,
                body: Box::new(MathNode::row(body)),
            })
        }
        "menclose" => {
            let notation = node.attribute("notation").unwrap_or("longdiv");
            match notation {
                "radical" => Ok(MathNode::Sqrt(Box::new(convert_children(node)?))),
                "box" | "roundedbox" | "top" | "bottom" => convert_children(node),
                other => Err(MathError::Unsupported(format!(
                    "this version cannot carry the {other} enclosure"
                ))),
            }
        }
        "none" | "mprescripts" => Ok(MathNode::Row(Vec::new())),
        other => Err(MathError::Unsupported(format!(
            "this version cannot carry the <{other}> element"
        ))),
    }
}

/// The element children of `node`, when there are exactly `expected` of them.
fn exact_children<'a, 'b>(
    node: XmlNode<'a, 'b>,
    name: &str,
    expected: usize,
) -> Result<Vec<XmlNode<'a, 'b>>, MathError> {
    let children = elements(node);
    if children.len() != expected {
        return Err(MathError::Syntax(format!(
            "<{name}> needs {expected} child elements, found {}",
            children.len()
        )));
    }
    Ok(children)
}

fn table_rows(node: XmlNode<'_, '_>) -> Result<Vec<Vec<MathNode>>, MathError> {
    let mut rows = Vec::new();
    for row in elements(node) {
        let mut cells = Vec::new();
        for cell in elements(row) {
            cells.push(convert_element(cell)?);
        }
        rows.push(cells);
    }
    Ok(rows)
}

fn text_of(node: XmlNode<'_, '_>) -> String {
    let mut out = String::new();
    for descendant in node.descendants() {
        if descendant.is_text()
            && let Some(text) = descendant.text()
        {
            out.push_str(text);
        }
    }
    out
}

fn mspace_em(node: XmlNode<'_, '_>) -> f64 {
    let Some(width) = node.attribute("width") else {
        return 0.25;
    };
    let trimmed = width.trim();
    if let Some(em) = trimmed.strip_suffix("em") {
        return em.trim().parse::<f64>().unwrap_or(0.25);
    }
    if let Some(px) = trimmed.strip_suffix("px") {
        return px.trim().parse::<f64>().map(|px| px / 16.0).unwrap_or(0.25);
    }
    if let Some(percent) = trimmed.strip_suffix('%') {
        return percent
            .trim()
            .parse::<f64>()
            .map(|percent| percent / 100.0)
            .unwrap_or(0.25);
    }
    0.25
}

fn normalize_color(color: &str) -> String {
    let trimmed = color.trim();
    if trimmed.starts_with('#') {
        return trimmed.to_owned();
    }
    match trimmed {
        "black" => String::from("#000000"),
        "white" => String::from("#FFFFFF"),
        "red" => String::from("#FF0000"),
        "green" => String::from("#008000"),
        "blue" => String::from("#0000FF"),
        "yellow" => String::from("#FFFF00"),
        "cyan" => String::from("#00FFFF"),
        "magenta" => String::from("#FF00FF"),
        "gray" | "grey" => String::from("#808080"),
        "orange" => String::from("#FFA500"),
        "purple" => String::from("#800080"),
        other => other.to_owned(),
    }
}

/// The MathML named entities this reader knows, as the characters they stand
/// for. XML itself defines five; MathML's own names are replaced before
/// parsing so a document copied from a browser or from WinUI still reads.
const MATHML_ENTITIES: [(&str, char); 24] = [
    ("InvisibleTimes", '\u{2062}'),
    ("InvisibleComma", '\u{2063}'),
    ("ApplyFunction", '\u{2061}'),
    ("DifferentialD", '\u{2146}'),
    ("ExponentialE", '\u{2147}'),
    ("ImaginaryI", '\u{2148}'),
    ("LeftArrow", '\u{2190}'),
    ("RightArrow", '\u{2192}'),
    ("LeftRightArrow", '\u{2194}'),
    ("DoubleLeftRightArrow", '\u{21D4}'),
    ("Element", '\u{2208}'),
    ("NotElement", '\u{2209}'),
    ("ForAll", '\u{2200}'),
    ("Exists", '\u{2203}'),
    ("EmptySet", '\u{2205}'),
    ("Infin", '\u{221E}'),
    ("Sum", '\u{2211}'),
    ("Product", '\u{220F}'),
    ("Integral", '\u{222B}'),
    ("MinusPlus", '\u{2213}'),
    ("PlusMinus", '\u{00B1}'),
    ("Sqrt", '\u{221A}'),
    ("Subset", '\u{2282}'),
    ("SubsetEqual", '\u{2286}'),
];

fn expand_named_entities(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find(';') else {
            out.push('&');
            rest = after;
            continue;
        };
        let name = &after[..end];
        if let Some((_, character)) = MATHML_ENTITIES.iter().find(|(known, _)| *known == name) {
            out.push_str(&format!("&#x{:X};", *character as u32));
            rest = &after[end + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Write the structure as MathML that browsers and WinUI can read.
pub fn mathml_from_ast(node: &MathNode, display: MathDisplayMode) -> Result<String, MathError> {
    crate::math::latex::bound(node)?;
    let mut out = String::new();
    out.push_str("<math xmlns=\"");
    out.push_str(MATHML_NAMESPACE);
    out.push('"');
    if display.is_block() {
        out.push_str(" display=\"block\"");
    }
    out.push('>');
    write_mathml(node, &mut out);
    out.push_str("</math>");
    if out.len() > MAX_MATHML_LEN {
        return Err(MathError::TooComplex(format!(
            "the formula writes out as {} bytes of MathML, over the {} byte limit",
            out.len(),
            MAX_MATHML_LEN
        )));
    }
    Ok(out)
}

fn write_mathml(node: &MathNode, out: &mut String) {
    match node {
        MathNode::Number(text) => token(out, "mn", text),
        MathNode::Identifier(text) => token(out, "mi", text),
        MathNode::Operator(text) => token(out, "mo", text),
        MathNode::Text(text) => token(out, "mtext", text),
        MathNode::Function(name) => {
            out.push_str("<mi mathvariant=\"normal\">");
            out.push_str(&escape_xml(name));
            out.push_str("</mi>");
        }
        MathNode::Space(em) => {
            out.push_str("<mspace width=\"");
            out.push_str(&format!("{em:.4}"));
            out.push_str("em\"/>");
        }
        MathNode::Row(nodes) => {
            out.push_str("<mrow>");
            for child in nodes {
                write_mathml(child, out);
            }
            out.push_str("</mrow>");
        }
        MathNode::Fraction {
            numerator,
            denominator,
            bar,
        } => {
            out.push_str("<mfrac");
            if !bar {
                out.push_str(" linethickness=\"0\"");
            }
            out.push('>');
            write_mathml(numerator, out);
            write_mathml(denominator, out);
            out.push_str("</mfrac>");
        }
        MathNode::Sqrt(body) => {
            out.push_str("<msqrt>");
            write_mathml(body, out);
            out.push_str("</msqrt>");
        }
        MathNode::Root { index, body } => {
            out.push_str("<mroot>");
            write_mathml(body, out);
            write_mathml(index, out);
            out.push_str("</mroot>");
        }
        MathNode::Scripts {
            base,
            subscript,
            superscript,
        } => {
            let tag = match (subscript.is_some(), superscript.is_some()) {
                (true, true) => "msubsup",
                (true, false) => "msub",
                (false, true) => "msup",
                (false, false) => {
                    write_mathml(base, out);
                    return;
                }
            };
            out.push('<');
            out.push_str(tag);
            out.push('>');
            write_mathml(base, out);
            if let Some(subscript) = subscript {
                write_mathml(subscript, out);
            }
            if let Some(superscript) = superscript {
                write_mathml(superscript, out);
            }
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
        MathNode::UnderOver {
            base,
            under,
            over,
            accent_over,
            accent_under,
        } => {
            let tag = match (under.is_some(), over.is_some()) {
                (true, true) => "munderover",
                (true, false) => "munder",
                (false, true) => "mover",
                (false, false) => {
                    write_mathml(base, out);
                    return;
                }
            };
            out.push('<');
            out.push_str(tag);
            if *accent_over {
                out.push_str(" accent=\"true\"");
            }
            if *accent_under {
                out.push_str(" accentunder=\"true\"");
            }
            out.push('>');
            write_mathml(base, out);
            if let Some(under) = under {
                write_mathml(under, out);
            }
            if let Some(over) = over {
                write_mathml(over, out);
            }
            out.push_str("</");
            out.push_str(tag);
            out.push('>');
        }
        MathNode::Accent { base, mark, under } => {
            let tag = if *under { "munder" } else { "mover" };
            out.push('<');
            out.push_str(tag);
            out.push_str(if *under {
                " accentunder=\"true\">"
            } else {
                " accent=\"true\">"
            });
            write_mathml(base, out);
            out.push_str("<mo stretchy=\"true\">");
            out.push_str(&escape_xml(&mark.char().to_string()));
            out.push_str("</mo></");
            out.push_str(tag);
            out.push('>');
        }
        MathNode::Delimited { open, close, body } => {
            out.push_str("<mrow>");
            fence(out, open);
            write_mathml(body, out);
            fence(out, close);
            out.push_str("</mrow>");
        }
        MathNode::Matrix { rows, open, close } => {
            out.push_str("<mrow>");
            fence(out, open);
            out.push_str("<mtable>");
            for cells in rows {
                out.push_str("<mtr>");
                for cell in cells {
                    out.push_str("<mtd>");
                    write_mathml(cell, out);
                    out.push_str("</mtd>");
                }
                out.push_str("</mtr>");
            }
            out.push_str("</mtable>");
            fence(out, close);
            out.push_str("</mrow>");
        }
        MathNode::Style {
            variant,
            color,
            background,
            body,
        } => {
            out.push_str("<mstyle");
            if let Some(variant) = variant {
                out.push_str(" mathvariant=\"");
                out.push_str(variant.as_str());
                out.push('"');
            }
            if let Some(color) = color {
                out.push_str(" mathcolor=\"");
                out.push_str(&escape_xml(color));
                out.push('"');
            }
            if let Some(background) = background {
                out.push_str(" mathbackground=\"");
                out.push_str(&escape_xml(background));
                out.push('"');
            }
            out.push('>');
            write_mathml(body, out);
            out.push_str("</mstyle>");
        }
    }
}

fn token(out: &mut String, tag: &str, text: &str) {
    out.push('<');
    out.push_str(tag);
    out.push('>');
    out.push_str(&escape_xml(text));
    out.push_str("</");
    out.push_str(tag);
    out.push('>');
}

fn fence(out: &mut String, value: &str) {
    let text = fence_text(value);
    if text.is_empty() {
        return;
    }
    out.push_str("<mo fence=\"true\" stretchy=\"true\">");
    out.push_str(&escape_xml(text));
    out.push_str("</mo>");
}

fn escape_xml(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::math::ast::MathNode;
    use crate::math::error::MathError;
    use crate::math::expression::MathDisplayMode;
    use crate::math::latex::ast_from_latex;
    use crate::math::mathml::{MAX_MATHML_LEN, ast_from_mathml, mathml_from_ast};

    const HEAD: &str = r#"<math xmlns="http://www.w3.org/1998/Math/MathML">"#;

    fn document(body: &str) -> String {
        format!("{HEAD}{body}</math>")
    }

    #[test]
    fn a_fraction_and_a_root_come_through() {
        let source = document("<mfrac><mn>1</mn><mn>2</mn></mfrac><msqrt><mi>x</mi></msqrt>");
        let read = ast_from_mathml(&source).expect("reads");
        assert_eq!(read.display, MathDisplayMode::Inline);
        let MathNode::Row(items) = read.node else {
            panic!("two children");
        };
        assert!(matches!(items[0], MathNode::Fraction { .. }));
        assert!(matches!(items[1], MathNode::Sqrt(_)));
    }

    #[test]
    fn a_display_attribute_is_read() {
        let source =
            r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><mi>x</mi></math>"#;
        assert_eq!(
            ast_from_mathml(source).expect("reads").display,
            MathDisplayMode::Block
        );
    }

    #[test]
    fn scripts_and_a_grid_come_through() {
        let source = document(
            "<msubsup><mi>x</mi><mi>i</mi><mn>2</mn></msubsup>\
             <mtable><mtr><mtd><mi>a</mi></mtd><mtd><mi>b</mi></mtd></mtr>\
             <mtr><mtd><mi>c</mi></mtd><mtd><mi>d</mi></mtd></mtr></mtable>",
        );
        let MathNode::Row(items) = ast_from_mathml(&source).expect("reads").node else {
            panic!("two children");
        };
        assert!(matches!(items[0], MathNode::Scripts { .. }));
        let MathNode::Matrix { rows, .. } = &items[1] else {
            panic!("a matrix");
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].len(), 2);
    }

    #[test]
    fn a_mfenced_group_keeps_its_fences() {
        let source = document(r#"<mfenced open="(" close=")"><mi>a</mi></mfenced>"#);
        let node = ast_from_mathml(&source).expect("reads").node;
        let MathNode::Delimited { open, close, .. } = node else {
            panic!("a delimited group");
        };
        assert_eq!(open, "(");
        assert_eq!(close, ")");
    }

    #[test]
    fn a_script_without_its_script_is_refused() {
        let source = document("<msup><mi>x</mi></msup>");
        assert!(matches!(
            ast_from_mathml(&source),
            Err(MathError::Syntax(_))
        ));
    }

    #[test]
    fn extra_children_in_a_script_are_refused_not_dropped() {
        let source = document("<msup><mi>x</mi><mn>2</mn><mn>3</mn></msup>");
        assert!(matches!(
            ast_from_mathml(&source),
            Err(MathError::Syntax(_))
        ));
        let source = document("<munderover><mo>∑</mo><mi>i</mi></munderover>");
        assert!(matches!(
            ast_from_mathml(&source),
            Err(MathError::Syntax(_))
        ));
    }

    #[test]
    fn a_mfenced_group_keeps_its_separators() {
        let source = document("<mfenced><mn>1</mn><mn>2</mn></mfenced>");
        let node = ast_from_mathml(&source).expect("reads").node;
        assert_eq!(node.plain(), "(1,2)");
    }

    #[test]
    fn a_mfenced_group_keeps_a_declared_separator() {
        let source = document(r#"<mfenced separators=";"><mn>1</mn><mn>2</mn></mfenced>"#);
        let node = ast_from_mathml(&source).expect("reads").node;
        assert_eq!(node.plain(), "(1;2)");
    }

    #[test]
    fn a_mfenced_group_repeats_its_last_separator() {
        // MathML 3: a separator list shorter than the gaps repeats its last
        // entry. Cycling instead reads 8+3-2-1 as 8+3-2+1, a different number.
        let source = document(
            "<mfenced separators=\"+-\"><mn>8</mn><mn>3</mn><mn>2</mn><mn>1</mn></mfenced>",
        );
        let node = ast_from_mathml(&source).expect("reads").node;
        assert_eq!(node.plain(), "(8+3-2-1)");
    }

    #[test]
    fn a_mfenced_group_round_trips_with_its_separators() {
        let source = document("<mfenced><mn>1</mn><mn>2</mn></mfenced>");
        let read = ast_from_mathml(&source).expect("reads");
        let xml = mathml_from_ast(&read.node, MathDisplayMode::Inline).expect("writes");
        let back = ast_from_mathml(&xml).expect("reads back");
        // The writer spells mfenced as an mrow with fence operators, so the
        // wrapper may change; what a reader sees must not.
        assert_eq!(back.node.plain(), read.node.plain());
        assert_eq!(back.node.plain(), "(1,2)");
    }

    #[test]
    fn a_named_entity_is_expanded() {
        let source = document("<mi>a</mi><mo>&InvisibleTimes;</mo><mi>b</mi>");
        let MathNode::Row(items) = ast_from_mathml(&source).expect("reads").node else {
            panic!("three children");
        };
        assert!(matches!(&items[1], MathNode::Operator(text) if text == "\u{2062}"));
    }

    #[test]
    fn a_linear_formula_written_as_mathml_reads_back() {
        for source in crate::math::test_sources::REQUIRED {
            let ast = ast_from_latex(source).unwrap_or_else(|error| panic!("{source}: {error}"));
            for display in [MathDisplayMode::Inline, MathDisplayMode::Block] {
                let written = mathml_from_ast(&ast, display)
                    .unwrap_or_else(|error| panic!("{source}: {error}"));
                let back = ast_from_mathml(&written)
                    .unwrap_or_else(|error| panic!("{source} wrote {written}: {error}"));
                assert_eq!(back.node, ast, "{source} wrote {written}");
                assert_eq!(back.display, display);
            }
        }
    }

    #[test]
    fn a_document_that_is_not_math_is_refused() {
        let error = ast_from_mathml("<html><body/></html>").expect_err("not math");
        assert!(matches!(error, MathError::Syntax(_)), "{error}");
    }

    #[test]
    fn broken_xml_is_refused() {
        let error = ast_from_mathml("<math>").expect_err("broken");
        assert!(matches!(error, MathError::Syntax(_)), "{error}");
    }

    fn nested(count: usize) -> String {
        let mut source = String::from(HEAD);
        for _ in 0..count {
            source.push_str("<mrow>");
        }
        source.push_str("<mi>x</mi>");
        for _ in 0..count {
            source.push_str("</mrow>");
        }
        source.push_str("</math>");
        source
    }

    #[test]
    fn a_deeply_nested_document_is_refused_instead_of_overflowing_the_stack() {
        let error = ast_from_mathml(&nested(300)).expect_err("too deep");
        assert!(matches!(error, MathError::TooComplex(_)), "{error}");
        assert!(
            ast_from_mathml(&nested(60)).is_ok(),
            "ordinary nesting still reads"
        );
    }

    #[test]
    fn an_oversized_document_is_refused_before_it_is_parsed() {
        let long = document(&"0".repeat(MAX_MATHML_LEN));
        let error = ast_from_mathml(&long).expect_err("too long");
        assert!(matches!(error, MathError::TooLong { .. }), "{error}");
    }

    /// The formula WinUI Gallery's Working with MathML sample sets with
    /// `SetMathML`, prefix, `mfenced`, block display and colours included.
    #[test]
    fn the_gallery_formula_reads_with_its_display_and_colours() {
        let source = [
            "<mml:math xmlns:mml=\"http://www.w3.org/1998/Math/MathML\" display=\"block\">",
            "  <mml:mi mathcolor=\"#000000\">x</mml:mi>",
            "  <mml:mo mathcolor=\"#000000\">∈</mml:mo>",
            "  <mml:mi mathcolor=\"#000000\">P</mml:mi>",
            "  <mml:mfenced>",
            "    <mml:mrow>",
            "      <mml:mi mathcolor=\"#000000\">A</mml:mi>",
            "    </mml:mrow>",
            "  </mml:mfenced>",
            "  <mml:mo mathcolor=\"#000000\">↔</mml:mo>",
            "  <mml:mi mathcolor=\"#000000\">x</mml:mi>",
            "  <mml:mo mathcolor=\"#000000\">⊆</mml:mo>",
            "  <mml:mi mathcolor=\"#000000\">A</mml:mi>",
            "</mml:math>",
        ]
        .join("\n");
        let read = ast_from_mathml(&source).expect("the Gallery formula reads");
        assert_eq!(read.display, MathDisplayMode::Block);
        let MathNode::Row(ref items) = read.node else {
            panic!("a row of eight children");
        };
        assert_eq!(items.len(), 8, "every child of the Gallery formula stays");
        let MathNode::Delimited { open, close, .. } = &items[3] else {
            panic!("the mfenced group is a delimited group");
        };
        assert_eq!((open.as_str(), close.as_str()), ("(", ")"));
        let MathNode::Style { color, body, .. } = &items[0] else {
            panic!("mathcolor is an explicit style");
        };
        assert_eq!(color.as_deref(), Some("#000000"));
        assert!(matches!(**body, MathNode::Identifier(_)));
        let written = mathml_from_ast(&read.node, MathDisplayMode::Block).expect("writes");
        assert!(written.contains("display=\"block\""));
        assert!(written.contains("mathcolor=\"#000000\""));
        assert!(
            written.contains("&#x2288;") || written.contains("\u{2288}") || written.contains("⊆"),
            "{written}"
        );
        // The writer spells the mfenced group as the standard mrow with
        // fence operators, so the re-read formula has the same reading but
        // three children where mfenced had one delimited group.
        assert!(written.contains("<mo fence=\"true\""), "{written}");
        let back = ast_from_mathml(&written).expect("reads back");
        assert_eq!(back.display, MathDisplayMode::Block);
        assert_eq!(back.node.plain(), read.node.plain());
    }
}
