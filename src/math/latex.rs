//! Between the shared structure and TeX.
//!
//! [`ast_from_latex`] reads TeX with the same parser the typesetter uses, and
//! [`latex_from_ast`] writes TeX that the typesetter accepts, which is what lets
//! a MathML or UnicodeMath formula render through the one layout path instead of
//! growing a second one.

use ratex_parser::parse_node::{Measurement, ParseNode};

use crate::math::ast::{MathAccent, MathNode, MathVariant, fence_text};
use crate::math::error::MathError;

/// The TeX spellings of the accent marks this structure holds.
const ACCENTS: [(&str, MathAccent); 20] = [
    (r"\hat", MathAccent::Hat),
    (r"\widehat", MathAccent::WideHat),
    (r"\tilde", MathAccent::Tilde),
    (r"\widetilde", MathAccent::WideTilde),
    (r"\bar", MathAccent::Bar),
    (r"\dot", MathAccent::Dot),
    (r"\ddot", MathAccent::DoubleDot),
    (r"\dddot", MathAccent::DoubleDot),
    (r"\vec", MathAccent::RightArrow),
    (r"\overrightarrow", MathAccent::RightArrow),
    (r"\overleftarrow", MathAccent::LeftArrow),
    (r"\overleftrightarrow", MathAccent::LeftRightArrow),
    (r"\overrightharpoon", MathAccent::RightHarpoon),
    (r"\overleftharpoon", MathAccent::LeftHarpoon),
    (r"\check", MathAccent::Check),
    (r"\breve", MathAccent::Breve),
    (r"\mathring", MathAccent::Ring),
    (r"\acute", MathAccent::Hat),
    (r"\grave", MathAccent::Hat),
    (r"\ddot", MathAccent::Diaeresis),
];

/// The TeX spellings of the named functions (set upright, not italic).
const FUNCTIONS: [&str; 31] = [
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh",
    "coth", "log", "ln", "lg", "exp", "lim", "liminf", "limsup", "max", "min", "sup", "inf", "det",
    "gcd", "deg", "dim", "ker", "hom", "arg",
];

/// The operators whose scripts go above and below them, not beside them.
const LIMIT_SYMBOLS: [char; 14] = [
    '\u{2211}', '\u{220F}', '\u{2210}', '\u{22C3}', '\u{22C2}', '\u{2A01}', '\u{2A02}', '\u{2A00}',
    '\u{2A04}', '\u{2A06}', '\u{22C1}', '\u{22C0}', '\u{2211}', '\u{222B}',
];

/// The named functions whose scripts go above and below them.
const LIMIT_FUNCTIONS: [&str; 10] = [
    "lim", "liminf", "limsup", "max", "min", "sup", "inf", "det", "gcd", "Pr",
];

/// Whether a name is one of the functions set upright beside its argument.
pub(crate) fn is_function_name(name: &str) -> bool {
    FUNCTIONS.contains(&name)
}

/// Read TeX into the shared structure.
pub fn ast_from_latex(source: &str) -> Result<MathNode, MathError> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(MathError::Empty);
    }
    let nodes = ratex_parser::parse(trimmed)
        .map_err(|error| MathError::Syntax(format!("cannot read the formula: {error}")))?;
    let node = row_of(&nodes)?;
    bound(&node)?;
    Ok(node)
}

/// Write the structure as TeX the typesetter accepts.
pub fn latex_from_ast(node: &MathNode) -> Result<String, MathError> {
    bound(node)?;
    let mut out = String::new();
    write_latex(node, &mut out);
    if out.len() > crate::math::ast::MAX_LATEX_LEN {
        return Err(MathError::TooComplex(format!(
            "the formula writes out as {} bytes of TeX, over the {} byte limit",
            out.len(),
            crate::math::ast::MAX_LATEX_LEN
        )));
    }
    Ok(out)
}

/// Refuse a structure that is past the size bounds, so a conversion cannot be
/// used to ask for unbounded work.
pub fn bound(node: &MathNode) -> Result<(), MathError> {
    let nodes = node.node_count();
    if nodes > crate::math::ast::MAX_AST_NODES {
        return Err(MathError::TooComplex(format!(
            "the formula holds {nodes} pieces, over the {} piece limit",
            crate::math::ast::MAX_AST_NODES
        )));
    }
    let depth = node.depth();
    if depth > crate::math::ast::MAX_AST_DEPTH {
        return Err(MathError::TooComplex(format!(
            "the formula nests {depth} deep, over the {} level limit",
            crate::math::ast::MAX_AST_DEPTH
        )));
    }
    Ok(())
}

fn row_of(body: &[ParseNode]) -> Result<MathNode, MathError> {
    let mut nodes = Vec::with_capacity(body.len());
    for child in body {
        nodes.push(convert(child)?);
    }
    Ok(MathNode::row(nodes))
}

fn row_of_text(body: &[ParseNode]) -> Result<String, MathError> {
    let mut out = String::new();
    for child in body {
        match child {
            ParseNode::TextOrd { text, .. } | ParseNode::MathOrd { text, .. } => {
                out.push_str(&resolve(text)?);
            }
            ParseNode::SpacingNode { text, .. } => out.push_str(&spacing_text(text)),
            ParseNode::Atom { text, .. } | ParseNode::OpToken { text, .. } => {
                out.push_str(&resolve(text)?);
            }
            other => {
                let inner = convert(other)?;
                out.push_str(&inner.plain());
            }
        }
    }
    Ok(out)
}

fn convert(node: &ParseNode) -> Result<MathNode, MathError> {
    match node {
        ParseNode::Atom { text, .. } => Ok(MathNode::Operator(resolve(text)?)),
        ParseNode::OpToken { text, .. } | ParseNode::AccentToken { text, .. } => {
            Ok(MathNode::Operator(resolve(text)?))
        }
        ParseNode::MathOrd { text, .. } => Ok(MathNode::Identifier(resolve(text)?)),
        ParseNode::TextOrd { text, .. } => {
            let text = resolve(text)?;
            Ok(classify_ord(text))
        }
        ParseNode::SpacingNode { text, .. } => Ok(MathNode::Space(spacing_em(text))),
        ParseNode::Kern { dimension, .. } => Ok(MathNode::Space(dimension_em(dimension))),
        ParseNode::OrdGroup { body, .. }
        | ParseNode::Styling { body, .. }
        | ParseNode::Sizing { body, .. }
        | ParseNode::MClass { body, .. } => row_of(body),
        ParseNode::SupSub { base, sup, sub, .. } => {
            let base = match base {
                Some(base) => convert(base)?,
                None => MathNode::Row(Vec::new()),
            };
            let sup = sup.as_deref().map(convert).transpose()?;
            let sub = sub.as_deref().map(convert).transpose()?;
            Ok(attach_scripts(base, sub, sup))
        }
        ParseNode::GenFrac {
            numer,
            denom,
            has_bar_line,
            left_delim,
            right_delim,
            ..
        } => {
            let fraction = MathNode::Fraction {
                numerator: Box::new(convert(numer)?),
                denominator: Box::new(convert(denom)?),
                bar: *has_bar_line,
            };
            Ok(match (left_delim, right_delim) {
                (Some(left), Some(right)) => MathNode::Delimited {
                    open: fence_name(left),
                    close: fence_name(right),
                    body: Box::new(fraction),
                },
                _ => fraction,
            })
        }
        ParseNode::Sqrt { body, index, .. } => {
            let body = Box::new(convert(body)?);
            Ok(match index {
                Some(index) => MathNode::Root {
                    index: Box::new(convert(index)?),
                    body,
                },
                None => MathNode::Sqrt(body),
            })
        }
        ParseNode::Op {
            name, symbol, body, ..
        } => {
            if let Some(body) = body {
                return row_of(body);
            }
            let Some(name) = name.as_deref() else {
                return Err(MathError::Unsupported(String::from(
                    "an operator with neither a name nor a body",
                )));
            };
            Ok(operator_node(name, *symbol)?)
        }
        ParseNode::OperatorName { body, .. } => Ok(MathNode::Function(row_of_text(body)?)),
        ParseNode::Text { body, .. } => Ok(MathNode::Text(row_of_text(body)?)),
        ParseNode::Font { font, body, .. } => Ok(MathNode::Style {
            variant: Some(variant_of(font)),
            color: None,
            background: None,
            body: Box::new(convert(body)?),
        }),
        ParseNode::Color { color, body, .. } => Ok(MathNode::Style {
            variant: None,
            color: Some(normalize_color(color)),
            background: None,
            body: Box::new(row_of(body)?),
        }),
        ParseNode::Accent { label, base, .. } => Ok(MathNode::Accent {
            base: Box::new(convert(base)?),
            mark: accent_of(label)?,
            under: false,
        }),
        ParseNode::AccentUnder { label, base, .. } => Ok(MathNode::Accent {
            base: Box::new(convert(base)?),
            mark: accent_of(label)?,
            under: true,
        }),
        ParseNode::Overline { body, .. } => Ok(MathNode::UnderOver {
            base: Box::new(convert(body)?),
            under: None,
            over: Some(Box::new(MathNode::Operator(String::from("\u{203E}")))),
            accent_over: true,
            accent_under: false,
        }),
        ParseNode::Underline { body, .. } => Ok(MathNode::UnderOver {
            base: Box::new(convert(body)?),
            under: Some(Box::new(MathNode::Operator(String::from("\u{02CD}")))),
            over: None,
            accent_over: false,
            accent_under: true,
        }),
        ParseNode::LeftRight {
            body, left, right, ..
        } => {
            let open = fence_name(left);
            let close = fence_name(right);
            let inner = row_of(body)?;
            Ok(match inner {
                MathNode::Matrix { rows, .. } => MathNode::Matrix { rows, open, close },
                body => MathNode::Delimited {
                    open,
                    close,
                    body: Box::new(body),
                },
            })
        }
        ParseNode::Array { body, .. } => Ok(MathNode::Matrix {
            rows: array_rows(body)?,
            open: String::new(),
            close: String::new(),
        }),
        ParseNode::Environment {
            name, name_group, ..
        } => {
            let inner = convert(name_group)?;
            let (open, close) = environment_fences(name);
            Ok(match inner {
                MathNode::Matrix { rows, .. } => MathNode::Matrix { rows, open, close },
                other => other,
            })
        }
        ParseNode::Middle { delim, .. } => Ok(MathNode::Operator(fence_name(delim))),
        other => Err(MathError::Unsupported(format!(
            "this version cannot carry {} yet",
            construct_name(other)
        ))),
    }
}

fn array_rows(body: &[Vec<ParseNode>]) -> Result<Vec<Vec<MathNode>>, MathError> {
    let mut rows = Vec::with_capacity(body.len());
    for row in body {
        let mut cells = Vec::with_capacity(row.len());
        for cell in row {
            let converted = convert(cell)?;
            // The parser drops an empty trailing row; the writer keeps one
            // alive with a zero-width kern in its last cell, which is not
            // content and is read back as the empty cell it stands for.
            cells.push(if is_matrix_padding(&converted) {
                MathNode::Row(Vec::new())
            } else {
                converted
            });
        }
        rows.push(cells);
    }
    Ok(rows)
}

fn is_matrix_padding(node: &MathNode) -> bool {
    match node {
        MathNode::Space(em) => *em == 0.0,
        MathNode::Row(items) => {
            items.len() == 1 && matches!(&items[0], MathNode::Space(em) if *em == 0.0)
        }
        _ => false,
    }
}

fn classify_ord(text: String) -> MathNode {
    let alphanumeric = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || ('\u{0370}'..='\u{03FF}').contains(&c));
    if alphanumeric {
        if text.chars().all(|c| c.is_ascii_digit()) {
            MathNode::Number(text)
        } else {
            MathNode::Identifier(text)
        }
    } else {
        MathNode::Operator(text)
    }
}

fn operator_node(name: &str, symbol: bool) -> Result<MathNode, MathError> {
    if symbol {
        return Ok(MathNode::Operator(char_of(name)?));
    }
    Ok(MathNode::Function(function_of(name)))
}

fn function_of(name: &str) -> String {
    let bare = name.trim_start_matches('\\');
    bare.to_owned()
}

fn char_of(name: &str) -> Result<String, MathError> {
    let info = ratex_font::get_math_symbol(name).ok_or_else(|| {
        MathError::Unsupported(format!("the symbol {name} is not in the math font"))
    })?;
    Ok(match info.codepoint {
        Some(codepoint) => codepoint.to_string(),
        None => error_for_symbol(name)?,
    })
}

fn error_for_symbol(name: &str) -> Result<String, MathError> {
    Err(MathError::Unsupported(format!(
        "the symbol {name} has no codepoint to write out"
    )))
}

/// The characters `raw` stands for: a command becomes its codepoint, and plain
/// text stays as it is.
fn resolve(raw: &str) -> Result<String, MathError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.starts_with('\\') {
        return char_of(trimmed);
    }
    let mut out = String::new();
    for c in trimmed.chars() {
        if c == '\\' {
            continue;
        }
        out.push(c);
    }
    Ok(out)
}

fn spacing_text(text: &str) -> String {
    match text {
        "~" => String::from(" "),
        other => other.to_owned(),
    }
}

fn spacing_em(text: &str) -> f64 {
    match text {
        "\\," | "\\thinspace" | "\\/" => 3.0 / 18.0,
        "\\:" | "\\>" | "\\medspace" => 4.0 / 18.0,
        "\\;" | "\\thickspace" => 5.0 / 18.0,
        "\\!" | "\\negthinspace" => -3.0 / 18.0,
        "\\negmedspace" => -4.0 / 18.0,
        "\\negthickspace" => -5.0 / 18.0,
        "\\quad" => 1.0,
        "\\qquad" => 2.0,
        "\\enspace" | "\\enskip" => 0.5,
        "\\space" | "\\ " | " " | "~" => 0.25,
        _ => 0.25,
    }
}

fn dimension_em(dimension: &Measurement) -> f64 {
    let number = dimension.number;
    let em = match dimension.unit.as_str() {
        "em" => number,
        "ex" => number * 0.431,
        "mu" => number / 18.0,
        "pt" => number / 10.0,
        "pc" => number * 1.2,
        "px" => number * 0.0625,
        "dd" => number * 0.107,
        "cc" => number * 1.284,
        "in" => number * 6.0,
        "cm" => number * 2.362,
        "mm" => number * 0.2362,
        "bp" => number * 0.0753,
        _ => number * 0.25,
    };
    (em * 10_000.0).round() / 10_000.0
}

fn accent_of(label: &str) -> Result<MathAccent, MathError> {
    let bare = label.trim();
    for (name, mark) in ACCENTS {
        if name == bare {
            return Ok(mark);
        }
    }
    Ok(match bare {
        "^" => MathAccent::Hat,
        "~" => MathAccent::Tilde,
        "\u{00AF}" | "\u{203E}" => MathAccent::Bar,
        "\u{02D9}" => MathAccent::Dot,
        "\u{00A8}" => MathAccent::DoubleDot,
        "\u{2192}" => MathAccent::RightArrow,
        "\u{2190}" => MathAccent::LeftArrow,
        "\u{2194}" => MathAccent::LeftRightArrow,
        other => {
            return Err(MathError::Unsupported(format!(
                "this version does not know the accent {other}"
            )));
        }
    })
}

fn variant_of(font: &str) -> MathVariant {
    match font.trim().trim_start_matches('\\') {
        "mathbf" | "bf" | "bold" => MathVariant::Bold,
        "mathit" | "it" => MathVariant::Italic,
        "boldsymbol" | "bm" | "mathbfit" => MathVariant::BoldItalic,
        "mathbb" | "Bbb" => MathVariant::DoubleStruck,
        "mathcal" | "cal" => MathVariant::Script,
        "mathscr" => MathVariant::Script,
        "mathfrak" | "frak" => MathVariant::Fraktur,
        "mathsf" | "sf" => MathVariant::SansSerif,
        "mathtt" | "tt" => MathVariant::Monospace,
        _ => MathVariant::Normal,
    }
}

/// Whether `color` is one of the forms `ratex-parser`'s color group accepts:
/// hex (`#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`), a name, or comma-separated
/// numbers. Anything else must not be written into a colour group raw.
fn is_tex_color(color: &str) -> bool {
    let bytes = color.as_bytes();
    if let Some(hex) = color.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8)
            && hex.bytes().all(|byte| byte.is_ascii_hexdigit());
    }
    if !bytes.is_empty() && bytes.iter().all(|byte| byte.is_ascii_alphabetic()) {
        return true;
    }
    if bytes.is_empty() {
        return false;
    }
    let numeric = |part: &str| {
        !part.is_empty()
            && part
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.')
            && part.bytes().any(|byte| byte.is_ascii_digit())
    };
    color.split(',').all(numeric)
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
        "brown" => String::from("#A52A2A"),
        other => other.to_owned(),
    }
}

fn fence_name(name: &str) -> String {
    let trimmed = name.trim();
    let mapped = match trimmed {
        "." | "" => "",
        "\\lvert" | "\\rvert" | "\\vert" | "\\mid" => "|",
        "\\|" | "\\Vert" | "\\lVert" | "\\rVert" => "\u{2016}",
        "\\{" | "\\lbrace" | "\\lbrack" => "{",
        "\\}" | "\\rbrace" | "\\rbrack" => "}",
        "\\langle" | "\\lang" => "\u{27E8}",
        "\\rangle" | "\\rang" => "\u{27E9}",
        "\\lfloor" => "\u{230A}",
        "\\rfloor" => "\u{230B}",
        "\\lceil" => "\u{2308}",
        "\\rceil" => "\u{2309}",
        "\\uparrow" => "\u{2191}",
        "\\downarrow" => "\u{2193}",
        "\\updownarrow" => "\u{2195}",
        "\\backslash" => "\\",
        "\\surd" => "\u{221A}",
        "\\#" => "#",
        "\\$" => "$",
        "\\%" => "%",
        "\\&" => "&",
        "\\_" => "_",
        other => other,
    };
    mapped.to_owned()
}

fn environment_fences(name: &str) -> (String, String) {
    match name.trim() {
        "pmatrix" => (String::from("("), String::from(")")),
        "bmatrix" => (String::from("["), String::from("]")),
        "Bmatrix" => (String::from("{"), String::from("}")),
        "vmatrix" | "Vmatrix" => (String::from("|"), String::from("|")),
        "cases" | "dcases" => (String::from("{"), String::new()),
        _ => (String::new(), String::new()),
    }
}

fn construct_name(node: &ParseNode) -> String {
    serde_json::to_value(node)
        .ok()
        .and_then(|value| {
            value
                .get("type")
                .and_then(|kind| kind.as_str())
                .map(str::to_owned)
        })
        .map(|kind| format!("the {kind} construct"))
        .unwrap_or_else(|| String::from("this construct"))
}

fn attach_scripts(base: MathNode, sub: Option<MathNode>, sup: Option<MathNode>) -> MathNode {
    let limits = match &base {
        MathNode::Operator(text) => text
            .chars()
            .next()
            .is_some_and(|c| LIMIT_SYMBOLS.contains(&c) && c != '\u{222B}'),
        MathNode::Function(name) => LIMIT_FUNCTIONS.contains(&name.as_str()),
        _ => false,
    };
    if limits {
        return MathNode::UnderOver {
            base: Box::new(base),
            under: sub.map(Box::new),
            over: sup.map(Box::new),
            accent_over: false,
            accent_under: false,
        };
    }
    if sub.is_none() && sup.is_none() {
        return base;
    }
    MathNode::Scripts {
        base: Box::new(base),
        subscript: sub.map(Box::new),
        superscript: sup.map(Box::new),
    }
}

fn is_single_atom(node: &MathNode) -> bool {
    !matches!(
        node,
        MathNode::Row(_) | MathNode::Space(_) | MathNode::UnderOver { .. }
    )
}

fn write_latex(node: &MathNode, out: &mut String) {
    match node {
        MathNode::Number(text) | MathNode::Operator(text) => out.push_str(&escape_math(text)),
        MathNode::Identifier(text) => {
            if text.chars().count() > 1 && text.chars().all(|c| c.is_ascii_alphabetic()) {
                out.push_str(r"\mathrm{");
                out.push_str(&escape_math(text));
                out.push('}');
            } else {
                out.push_str(&escape_math(text));
            }
        }
        MathNode::Text(text) => {
            out.push_str(r"\text{");
            out.push_str(&escape_text(text));
            out.push('}');
        }
        MathNode::Function(name) => {
            let bare = name.trim();
            if FUNCTIONS.contains(&bare) {
                out.push('\\');
                out.push_str(bare);
                out.push(' ');
            } else {
                out.push_str(r"\operatorname{");
                out.push_str(&escape_text(bare));
                out.push('}');
                out.push(' ');
            }
        }
        MathNode::Space(em) => out.push_str(space_command(*em)),
        MathNode::Row(nodes) => {
            for child in nodes {
                write_latex(child, out);
            }
        }
        MathNode::Fraction {
            numerator,
            denominator,
            bar,
        } => {
            out.push_str(if *bar { r"\frac{" } else { r"\binom{" });
            write_latex(numerator, out);
            out.push_str("}{");
            write_latex(denominator, out);
            out.push('}');
        }
        MathNode::Sqrt(body) => {
            out.push_str(r"\sqrt{");
            write_latex(body, out);
            out.push('}');
        }
        MathNode::Root { index, body } => {
            out.push_str(r"\sqrt[");
            write_latex(index, out);
            out.push_str("]{");
            write_latex(body, out);
            out.push('}');
        }
        MathNode::Scripts {
            base,
            subscript,
            superscript,
        } => {
            if is_single_atom(base) {
                write_latex(base, out);
            } else {
                out.push('{');
                write_latex(base, out);
                out.push('}');
            }
            if let Some(subscript) = subscript {
                out.push_str("_{");
                write_latex(subscript, out);
                out.push('}');
            }
            if let Some(superscript) = superscript {
                out.push_str("^{");
                write_latex(superscript, out);
                out.push('}');
            }
        }
        MathNode::UnderOver {
            base,
            under,
            over,
            accent_over,
            accent_under,
        } => write_under_over(
            base,
            under.as_deref(),
            over.as_deref(),
            *accent_over,
            *accent_under,
            out,
        ),
        MathNode::Accent { base, mark, under } => {
            if *under {
                out.push_str(r"\underset{");
                out.push_str(&escape_math(&mark.char().to_string()));
                out.push_str("}{");
                write_latex(base, out);
                out.push('}');
            } else {
                out.push_str(accent_command(*mark));
                out.push('{');
                write_latex(base, out);
                out.push('}');
            }
        }
        MathNode::Delimited { open, close, body } => {
            if open == "("
                && close == ")"
                && matches!(body.as_ref(), MathNode::Fraction { bar: false, .. })
            {
                write_latex(body, out);
                return;
            }
            out.push_str(r"\left");
            out.push_str(&latex_fence(open));
            write_latex(body, out);
            out.push_str(r"\right");
            out.push_str(&latex_fence(close));
        }
        MathNode::Matrix { rows, open, close } => {
            write_matrix(rows, open, close, out);
        }
        MathNode::Style {
            variant,
            color,
            background: _,
            body,
        } => {
            let mut opened = false;
            if let Some(color) = color {
                out.push_str(r"{\color{");
                // The parser's color group wants the colour itself, not TeX
                // text: `#ff0000` is valid, `\#ff0000` is not. Only a value
                // that could not be one of its colour forms is escaped, so a
                // MathML attribute can never inject formula syntax; such a
                // value is refused when the formula is laid out.
                let written = normalize_color(color);
                if is_tex_color(&written) {
                    out.push_str(&written);
                } else {
                    out.push_str(&escape_math(color.trim()));
                }
                out.push('}');
                opened = true;
            }
            if let Some(variant) = variant {
                out.push_str(variant_command(*variant));
            }
            out.push('{');
            write_latex(body, out);
            out.push('}');
            if opened {
                out.push('}');
            }
        }
    }
}

fn write_under_over(
    base: &MathNode,
    under: Option<&MathNode>,
    over: Option<&MathNode>,
    accent_over: bool,
    accent_under: bool,
    out: &mut String,
) {
    if !accent_over && !accent_under && native_limits(base) {
        write_latex(base, out);
        if let Some(under) = under {
            out.push_str("_{");
            write_latex(under, out);
            out.push('}');
        }
        if let Some(over) = over {
            out.push_str("^{");
            write_latex(over, out);
            out.push('}');
        }
        return;
    }
    if accent_over
        && !accent_under
        && let Some(over) = over
    {
        if is_bar(over) {
            out.push_str(r"\overline{");
            write_latex(base, out);
            out.push('}');
            return;
        }
        if let Some(mark) = accent_of_char(over) {
            out.push_str(accent_command(mark));
            out.push('{');
            write_latex(base, out);
            out.push('}');
            return;
        }
    }
    if accent_under && !accent_over {
        out.push_str(r"\underline{");
        write_latex(base, out);
        out.push('}');
        return;
    }
    match (under, over) {
        (Some(under), Some(over)) => {
            out.push_str(r"\underset{");
            write_latex(under, out);
            out.push_str(r"}{\overset{");
            write_latex(over, out);
            out.push_str("}{");
            write_latex(base, out);
            out.push_str("}}");
        }
        (Some(under), None) => {
            out.push_str(r"\underset{");
            write_latex(under, out);
            out.push_str("}{");
            write_latex(base, out);
            out.push('}');
        }
        (None, Some(over)) => {
            out.push_str(r"\overset{");
            write_latex(over, out);
            out.push_str("}{");
            write_latex(base, out);
            out.push('}');
        }
        (None, None) => write_latex(base, out),
    }
}

fn native_limits(base: &MathNode) -> bool {
    match base {
        MathNode::Operator(text) => text
            .chars()
            .next()
            .is_some_and(|character| character != '\u{222B}' && LIMIT_SYMBOLS.contains(&character)),
        MathNode::Function(name) => LIMIT_FUNCTIONS.contains(&name.as_str()),
        _ => false,
    }
}

fn write_matrix(rows: &[Vec<MathNode>], open: &str, close: &str, out: &mut String) {
    let environment = match (open, close) {
        ("(", ")") => Some("pmatrix"),
        ("[", "]") => Some("bmatrix"),
        ("{", "}") => Some("Bmatrix"),
        ("|", "|") => Some("vmatrix"),
        ("", "") => Some("matrix"),
        _ => None,
    };
    let wrap = environment.is_none();
    if wrap {
        out.push_str(r"\left");
        out.push_str(&latex_fence(open));
    }
    out.push_str(r"\begin{");
    out.push_str(environment.unwrap_or("matrix"));
    out.push('}');
    for (index, cells) in rows.iter().enumerate() {
        if index > 0 {
            out.push_str(r" \\ ");
        }
        let trailing_empty =
            index + 1 == rows.len() && cells.last().is_some_and(MathNode::is_empty_row);
        for (column, cell) in cells.iter().enumerate() {
            if column > 0 {
                out.push_str(" & ");
            }
            if trailing_empty && column + 1 == cells.len() {
                // An empty last row would be dropped when the source is read
                // again; a zero-width kern keeps the row without adding
                // content (see `is_matrix_padding`).
                out.push_str(r"\kern0em");
            } else {
                write_latex(cell, out);
            }
        }
    }
    out.push_str(r"\end{");
    out.push_str(environment.unwrap_or("matrix"));
    out.push('}');
    if wrap {
        out.push_str(r"\right");
        out.push_str(&latex_fence(close));
    }
}

fn is_bar(node: &MathNode) -> bool {
    matches!(node, MathNode::Operator(text) if text == "\u{203E}" || text == "\u{00AF}")
}

fn accent_of_char(node: &MathNode) -> Option<MathAccent> {
    let text = match node {
        MathNode::Operator(text) => text.as_str(),
        _ => return None,
    };
    let mut chars = text.chars();
    let first = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(match first {
        '\u{02C6}' => MathAccent::Hat,
        '\u{02DC}' => MathAccent::Tilde,
        '\u{02D9}' => MathAccent::Dot,
        '\u{00A8}' => MathAccent::DoubleDot,
        '\u{2192}' => MathAccent::RightArrow,
        '\u{2190}' => MathAccent::LeftArrow,
        '\u{2194}' => MathAccent::LeftRightArrow,
        '\u{02C7}' => MathAccent::Check,
        '\u{02D8}' => MathAccent::Breve,
        '\u{02DA}' => MathAccent::Ring,
        _ => return None,
    })
}

fn accent_command(mark: MathAccent) -> &'static str {
    match mark {
        MathAccent::Hat => r"\hat",
        MathAccent::WideHat => r"\widehat",
        MathAccent::Tilde => r"\tilde",
        MathAccent::WideTilde => r"\widetilde",
        MathAccent::Bar => r"\bar",
        MathAccent::Dot => r"\dot",
        MathAccent::DoubleDot | MathAccent::Diaeresis => r"\ddot",
        MathAccent::RightArrow => r"\vec",
        MathAccent::LeftArrow => r"\overleftarrow",
        MathAccent::LeftRightArrow => r"\overleftrightarrow",
        MathAccent::RightHarpoon => r"\overrightharpoon",
        MathAccent::LeftHarpoon => r"\overleftharpoon",
        MathAccent::Check => r"\check",
        MathAccent::Breve => r"\breve",
        MathAccent::Caron => r"\check",
        MathAccent::Circle | MathAccent::Ring => r"\mathring",
    }
}

fn variant_command(variant: MathVariant) -> &'static str {
    match variant {
        MathVariant::Normal => r"\mathrm",
        MathVariant::Bold => r"\mathbf",
        MathVariant::Italic => r"\mathit",
        MathVariant::BoldItalic => r"\boldsymbol",
        MathVariant::DoubleStruck => r"\mathbb",
        MathVariant::Script => r"\mathcal",
        MathVariant::BoldScript => r"\mathcal",
        MathVariant::Fraktur => r"\mathfrak",
        MathVariant::BoldFraktur => r"\mathfrak",
        MathVariant::SansSerif => r"\mathsf",
        MathVariant::BoldSansSerif => r"\mathsf",
        MathVariant::Monospace => r"\mathtt",
    }
}

fn space_command(em: f64) -> &'static str {
    if em >= 1.75 {
        r"\qquad"
    } else if em >= 0.75 {
        r"\quad"
    } else if em >= 0.4 {
        r"\enspace"
    } else if em >= 0.2 {
        r"\ "
    } else if em >= 0.08 {
        r"\,"
    } else if em >= 0.0 {
        ""
    } else {
        r"\!"
    }
}

fn latex_fence(fence: &str) -> String {
    match fence_text(fence) {
        "" => String::from("."),
        "{" => String::from(r"\{"),
        "}" => String::from(r"\}"),
        "\u{2016}" => String::from(r"\|"),
        "\u{27E8}" => String::from(r"\langle"),
        "\u{27E9}" => String::from(r"\rangle"),
        "\u{230A}" => String::from(r"\lfloor"),
        "\u{230B}" => String::from(r"\rfloor"),
        "\u{2308}" => String::from(r"\lceil"),
        "\u{2309}" => String::from(r"\rceil"),
        "\u{2191}" => String::from(r"\uparrow"),
        "\u{2193}" => String::from(r"\downarrow"),
        "\u{2195}" => String::from(r"\updownarrow"),
        other => other.to_owned(),
    }
}

fn escape_math(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str(r"\backslash"),
            '{' => out.push_str(r"\{"),
            '}' => out.push_str(r"\}"),
            '$' => out.push_str(r"\$"),
            '%' => out.push_str(r"\%"),
            '#' => out.push_str(r"\#"),
            '&' => out.push_str(r"\&"),
            '_' => out.push_str(r"\_"),
            '^' => out.push_str(r"\^"),
            '~' => out.push_str(r"\~"),
            ' ' => out.push_str(r"\ "),
            other => out.push(other),
        }
    }
    out
}

fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str(r"\backslash"),
            '{' => out.push_str(r"\{"),
            '}' => out.push_str(r"\}"),
            '$' => out.push_str(r"\$"),
            '%' => out.push_str(r"\%"),
            '#' => out.push_str(r"\#"),
            '&' => out.push_str(r"\&"),
            '_' => out.push_str(r"\_"),
            '^' => out.push_str(r"\^"),
            '~' => out.push_str(r"\~"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::math::error::MathError;
    use crate::math::latex::{ast_from_latex, latex_from_ast};

    fn round_trip(source: &str) {
        let first = ast_from_latex(source).unwrap_or_else(|error| panic!("{source}: {error}"));
        let written = latex_from_ast(&first).unwrap_or_else(|error| panic!("{source}: {error}"));
        let second = ast_from_latex(&written)
            .unwrap_or_else(|error| panic!("{source} wrote {written:?}: {error}"));
        assert_eq!(first, second, "{source} wrote {written:?}");
    }

    #[test]
    fn the_promised_formulas_round_trip() {
        for source in crate::math::test_sources::REQUIRED {
            round_trip(source);
        }
    }

    #[test]
    fn structures_round_trip() {
        for source in [
            r"\binom{n}{k}",
            r"\left[ \frac{1}{2} \right]",
            r"\overline{AB}",
            r"\hat{x}",
            r"\mathbf{v}",
            r"\text{if } x > 0",
            r"\sum_{i=1}^{n} i",
            r"\int_{0}^{1} x^2\,dx",
            r"\lim_{x \to 0} \frac{\sin x}{x}",
            r"\alpha + \beta = \gamma",
            // A colour read from MathML's `mathcolor` is written the way the
            // TeX parser wants it: the hash is part of the colour, not text.
            r"\color{#000000}{x}",
            r"\color{#FFFFFF}{x}",
            r"\color{red}{x+1}",
        ] {
            round_trip(source);
        }
    }

    #[test]
    fn a_matrix_ending_in_an_empty_cell_keeps_its_last_row() {
        use crate::math::ast::MathNode;
        let mut matrix = ast_from_latex(r"\begin{pmatrix}a & b \\ c & d\end{pmatrix}").unwrap();
        let MathNode::Matrix { rows, .. } = &mut matrix else {
            panic!("expected a matrix")
        };
        rows[0].push(MathNode::Row(Vec::new()));
        rows[1].push(MathNode::Row(Vec::new()));
        let written = latex_from_ast(&matrix).unwrap();
        assert_eq!(
            ast_from_latex(&written).unwrap(),
            matrix,
            "written: {written}"
        );
    }

    #[test]
    fn an_unsupported_construct_is_reported() {
        let error = ast_from_latex(r"\phantom{x}").expect_err("unsupported");
        assert!(
            matches!(error, MathError::Unsupported(_) | MathError::Syntax(_)),
            "{error}"
        );
        let error = ast_from_latex(r"\includegraphics{plot.png}").expect_err("undefined");
        assert!(matches!(error, MathError::Syntax(_)), "{error}");
    }

    #[test]
    fn a_formula_beyond_the_node_bound_is_refused() {
        let long = format!("{}x", "x+".repeat(3000));
        let error = ast_from_latex(&long).expect_err("too complex");
        assert!(matches!(error, MathError::TooComplex(_)), "{error}");
    }
}
