//! UnicodeMath in and out, for the linear input WinUI's math mode uses.
//!
//! WinUI turns what you type into a formula as you type it, following Unicode
//! Technical Note #28 ("Unicode Nearly Plain-Text Encoding of Mathematics").
//! This module reads a documented subset of that encoding and writes formulas
//! back into it, so a formula built from linear input can be shown as the text
//! it came from.
//!
//! # The subset this version reads
//!
//! * numbers, identifiers and operators written plainly: `2x + 1`
//! * scripts: `x^2`, `x_i`, `x_i^2`, with parentheses for longer arguments:
//!   `x^(n+1)`
//! * fractions written with `/`: `1/2`, `(a+b)/(c+d)`. The operands of `/` are
//!   the neighbouring terms, and a parenthesised operand loses its fences, as
//!   it does in Word
//! * roots: `√(x+1)`, `√x`, and the nth root `√(3&x)`
//! * large operators with limits: `∑_(i=1)^n i`, `∫_0^1 x^2 dx`
//! * matrices: `(a&b@c&d)`, with `&` between cells and `@` between rows
//! * TeX-style escapes for symbols and the structures above: `\pi`, `\alpha`,
//!   `\frac{a}{b}`, `\sqrt{x}`, `\text{if }`, `\hat{x}`
//! * named functions: `sin`, `cos`, `lim`, `log` and the rest of the list below
//!
//! Everything else in the note (nested matrices with bracket fences, equation
//! arrays, alignment markers, operator emulation) is outside this subset and is
//! reported as [`MathError::Unsupported`] instead of being guessed at.

use crate::math::ast::{MathAccent, MathNode, MathVariant};
use crate::math::error::MathError;

/// The most characters one linear formula may hold.
pub const MAX_UNICODE_MATH_LEN: usize = 8192;

/// The named functions read as upright names.
const FUNCTIONS: [&str; 31] = [
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh",
    "coth", "log", "ln", "lg", "exp", "lim", "liminf", "limsup", "max", "min", "sup", "inf", "det",
    "gcd", "deg", "dim", "ker", "hom", "arg",
];

/// The TeX spellings of the accent marks the reader accepts.
const ACCENTS: [(&str, MathAccent); 12] = [
    (r"\hat", MathAccent::Hat),
    (r"\widehat", MathAccent::WideHat),
    (r"\tilde", MathAccent::Tilde),
    (r"\widetilde", MathAccent::WideTilde),
    (r"\bar", MathAccent::Bar),
    (r"\dot", MathAccent::Dot),
    (r"\ddot", MathAccent::DoubleDot),
    (r"\vec", MathAccent::RightArrow),
    (r"\check", MathAccent::Check),
    (r"\breve", MathAccent::Breve),
    (r"\mathring", MathAccent::Ring),
    (r"\acute", MathAccent::Hat),
];

/// The operators whose limits go above and below them.
const LIMIT_SYMBOLS: [char; 12] = [
    '\u{2211}', '\u{220F}', '\u{2210}', '\u{22C3}', '\u{22C2}', '\u{2A01}', '\u{2A02}', '\u{2A00}',
    '\u{2A04}', '\u{2A06}', '\u{22C1}', '\u{22C0}',
];

/// Read a linear formula into the shared structure.
pub fn ast_from_unicode_math(source: &str) -> Result<MathNode, MathError> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(MathError::Empty);
    }
    if trimmed.len() > MAX_UNICODE_MATH_LEN {
        return Err(MathError::TooLong {
            len: trimmed.len(),
            max: MAX_UNICODE_MATH_LEN,
        });
    }
    let mut reader = Reader::new(trimmed);
    let node = reader.read_sequence(None)?;
    if !reader.at_end() {
        return Err(MathError::Syntax(format!(
            "cannot read the formula from position {}",
            reader.position()
        )));
    }
    crate::math::latex::bound(&node)?;
    Ok(node)
}

struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            at: 0,
        }
    }

    fn position(&self) -> usize {
        self.at
    }

    fn at_end(&self) -> bool {
        self.at >= self.chars.len()
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn next(&mut self) -> Option<char> {
        let character = self.peek();
        if character.is_some() {
            self.at += 1;
        }
        character
    }

    fn skip_spaces(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    /// Read terms until one of `stops` (or the end).
    fn read_sequence(&mut self, stops: Option<&[char]>) -> Result<MathNode, MathError> {
        let mut nodes: Vec<MathNode> = Vec::new();
        loop {
            self.skip_spaces();
            let Some(character) = self.peek() else {
                break;
            };
            if let Some(stops) = stops
                && stops.contains(&character)
            {
                break;
            }
            if matches!(character, ')' | ']' | '}' | '&' | '@' | ',') {
                break;
            }
            let term = self.read_term()?;
            nodes.push(term);
            self.skip_spaces();
            if self.peek() == Some('/') {
                self.next();
                self.skip_spaces();
                let denominator = self.read_term()?;
                let numerator = MathNode::row(nodes.split_off(nodes.len() - 1));
                nodes.push(MathNode::Fraction {
                    numerator: Box::new(unwrap_fences(numerator)),
                    denominator: Box::new(unwrap_fences(denominator)),
                    bar: true,
                });
            }
        }
        Ok(MathNode::row(nodes))
    }

    /// One operand with its scripts.
    fn read_term(&mut self) -> Result<MathNode, MathError> {
        let mut node = self.read_operand()?;
        loop {
            match self.peek() {
                Some('_') => {
                    self.next();
                    let argument = self.read_script_argument()?;
                    node = attach_script(node, Some(argument), None);
                }
                Some('^') => {
                    self.next();
                    let argument = self.read_script_argument()?;
                    node = attach_script(node, None, Some(argument));
                }
                _ => break,
            }
        }
        Ok(node)
    }

    fn read_script_argument(&mut self) -> Result<MathNode, MathError> {
        self.skip_spaces();
        match self.peek() {
            Some('(') => {
                self.next();
                let inner = self.read_sequence(Some(&[')']))?;
                self.expect(')')?;
                Ok(inner)
            }
            Some(_) => {
                let operand = self.read_operand()?;
                Ok(operand)
            }
            None => Err(MathError::Syntax(String::from(
                "a script needs a base at the end of the formula",
            ))),
        }
    }

    fn expect(&mut self, character: char) -> Result<(), MathError> {
        if self.peek() == Some(character) {
            self.next();
            Ok(())
        } else {
            Err(MathError::Syntax(format!(
                "a {} is missing at position {}",
                character,
                self.position()
            )))
        }
    }

    fn read_operand(&mut self) -> Result<MathNode, MathError> {
        self.skip_spaces();
        let Some(character) = self.peek() else {
            return Err(MathError::Syntax(String::from(
                "the formula ends where a term was expected",
            )));
        };
        match character {
            '(' => self.read_grouped('(', ')'),
            '[' => self.read_grouped('[', ']'),
            '{' => {
                self.next();
                let inner = self.read_sequence(Some(&['}']))?;
                self.expect('}')?;
                Ok(inner)
            }
            '\u{221A}' => {
                self.next();
                self.read_root()
            }
            '\\' => self.read_command(),
            _ if character.is_ascii_digit() => self.read_number(),
            _ if character.is_alphabetic() => self.read_letters(),
            _ => {
                self.next();
                Ok(MathNode::Operator(character.to_string()))
            }
        }
    }

    fn read_grouped(&mut self, open: char, close: char) -> Result<MathNode, MathError> {
        self.next();
        let mut rows: Vec<Vec<MathNode>> = Vec::new();
        let mut cells: Vec<MathNode> = Vec::new();
        loop {
            cells.push(self.read_sequence(Some(&[close, '&', '@']))?);
            match self.peek() {
                Some('&') => {
                    self.next();
                }
                Some('@') => {
                    self.next();
                    rows.push(std::mem::take(&mut cells));
                }
                Some(character) if character == close => {
                    self.next();
                    break;
                }
                _ => {
                    return Err(MathError::Syntax(format!(
                        "a {} is missing at position {}",
                        close,
                        self.position()
                    )));
                }
            }
        }
        if rows.is_empty() && cells.len() == 1 {
            let inner = cells.pop().expect("one cell");
            return Ok(match inner {
                MathNode::Matrix { rows, .. } => MathNode::Matrix {
                    rows,
                    open: open.to_string(),
                    close: close.to_string(),
                },
                other => MathNode::Delimited {
                    open: open.to_string(),
                    close: close.to_string(),
                    body: Box::new(other),
                },
            });
        }
        rows.push(cells);
        Ok(MathNode::Matrix {
            rows,
            open: open.to_string(),
            close: close.to_string(),
        })
    }

    fn read_root(&mut self) -> Result<MathNode, MathError> {
        self.skip_spaces();
        if self.peek() != Some('(') {
            let body = self.read_operand()?;
            return Ok(MathNode::Sqrt(Box::new(body)));
        }
        self.next();
        let first = self.read_sequence(Some(&[')', '&']))?;
        if self.peek() == Some('&') {
            self.next();
            let body = self.read_sequence(Some(&[')']))?;
            self.expect(')')?;
            return Ok(MathNode::Root {
                index: Box::new(unwrap_fences(first)),
                body: Box::new(unwrap_fences(body)),
            });
        }
        self.expect(')')?;
        Ok(MathNode::Sqrt(Box::new(unwrap_fences(first))))
    }

    fn read_number(&mut self) -> Result<MathNode, MathError> {
        let mut text = String::new();
        while let Some(character) = self.peek() {
            if character.is_ascii_digit() || character == '.' {
                text.push(character);
                self.next();
            } else {
                break;
            }
        }
        Ok(MathNode::Number(text))
    }

    fn read_letters(&mut self) -> Result<MathNode, MathError> {
        let start = self.at;
        while let Some(character) = self.peek() {
            if character.is_alphabetic() && !character.is_whitespace() {
                self.next();
            } else {
                break;
            }
        }
        let text: String = self.chars[start..self.at].iter().collect();
        if text.chars().count() == 1 {
            return Ok(MathNode::Identifier(text));
        }
        if FUNCTIONS.contains(&text.as_str()) {
            return Ok(MathNode::Function(text));
        }
        let mut nodes = Vec::with_capacity(text.chars().count());
        for character in text.chars() {
            nodes.push(MathNode::Identifier(character.to_string()));
        }
        Ok(MathNode::Row(nodes))
    }

    fn read_command(&mut self) -> Result<MathNode, MathError> {
        self.next();
        let start = self.at;
        while let Some(character) = self.peek() {
            if character.is_alphabetic() {
                self.next();
            } else {
                break;
            }
        }
        if self.at == start {
            let Some(character) = self.next() else {
                return Err(MathError::Syntax(String::from(
                    "the formula ends after a backslash",
                )));
            };
            if let Some(em) = spacing_command(character) {
                return Ok(MathNode::Space(em));
            }
            return Ok(MathNode::Operator(character.to_string()));
        }
        let name = format!(
            "\\{}",
            self.chars[start..self.at].iter().collect::<String>()
        );
        if let Some(accent) = ACCENTS.iter().find(|(known, _)| *known == name) {
            self.skip_spaces();
            let body = self.read_braced_argument()?;
            return Ok(MathNode::Accent {
                base: Box::new(body),
                mark: accent.1,
                under: false,
            });
        }
        match name.as_str() {
            r"\frac" => {
                let numerator = self.read_braced_argument()?;
                let denominator = self.read_braced_argument()?;
                return Ok(MathNode::Fraction {
                    numerator: Box::new(numerator),
                    denominator: Box::new(denominator),
                    bar: true,
                });
            }
            r"\binom" => {
                let numerator = self.read_braced_argument()?;
                let denominator = self.read_braced_argument()?;
                return Ok(MathNode::Fraction {
                    numerator: Box::new(numerator),
                    denominator: Box::new(denominator),
                    bar: false,
                });
            }
            r"\sqrt" => return self.read_root(),
            r"\text" => {
                let text = self.read_text_argument()?;
                return Ok(MathNode::Text(text));
            }
            r"\operatorname" => {
                let text = self.read_text_argument()?;
                return Ok(MathNode::Function(text));
            }
            r"\mathbf" | r"\mathrm" | r"\mathit" | r"\mathbb" | r"\mathcal" | r"\mathsf"
            | r"\mathtt" | r"\boldsymbol" => {
                let body = self.read_braced_argument()?;
                return Ok(MathNode::Style {
                    variant: Some(variant_of_command(&name)),
                    color: None,
                    background: None,
                    body: Box::new(body),
                });
            }
            _ => {}
        }
        let info = ratex_font::get_math_symbol(&name).ok_or_else(|| {
            MathError::Unsupported(format!(
                "the linear formula uses {name}, which is not a symbol this version knows"
            ))
        })?;
        let Some(codepoint) = info.codepoint else {
            return Err(MathError::Unsupported(format!(
                "{name} has no character to read as"
            )));
        };
        Ok(symbol_node(codepoint))
    }

    fn read_braced_argument(&mut self) -> Result<MathNode, MathError> {
        self.skip_spaces();
        if self.peek() == Some('{') {
            self.next();
            let inner = self.read_sequence(Some(&['}']))?;
            self.expect('}')?;
            return Ok(inner);
        }
        self.read_operand()
    }

    fn read_text_argument(&mut self) -> Result<String, MathError> {
        self.skip_spaces();
        if self.peek() != Some('{') {
            return Err(MathError::Syntax(String::from(
                "text needs a braced argument",
            )));
        }
        self.next();
        let mut text = String::new();
        let mut depth = 1usize;
        while let Some(character) = self.next() {
            match character {
                '{' => {
                    depth += 1;
                    text.push(character);
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(text);
                    }
                    text.push(character);
                }
                other => text.push(other),
            }
        }
        Err(MathError::Syntax(String::from(
            "the text of a formula is not closed",
        )))
    }
}

fn spacing_command(character: char) -> Option<f64> {
    let em: f64 = match character {
        ',' => 3.0 / 18.0,
        ':' => 4.0 / 18.0,
        ';' => 5.0 / 18.0,
        '!' => -3.0 / 18.0,
        ' ' => 0.25,
        _ => return None,
    };
    Some((em * 10_000.0).round() / 10_000.0)
}

fn space_text(em: f64) -> &'static str {
    if em >= 1.75 {
        r"\qquad "
    } else if em >= 0.75 {
        r"\quad "
    } else if em >= 0.4 {
        r"\enspace "
    } else if em >= 0.2 {
        r"\ "
    } else if em >= 0.08 {
        r"\,"
    } else if em >= -0.08 {
        ""
    } else {
        r"\!"
    }
}

fn variant_of_command(name: &str) -> MathVariant {
    match name {
        r"\mathbf" => MathVariant::Bold,
        r"\mathit" => MathVariant::Italic,
        r"\boldsymbol" => MathVariant::BoldItalic,
        r"\mathbb" => MathVariant::DoubleStruck,
        r"\mathcal" => MathVariant::Script,
        r"\mathsf" => MathVariant::SansSerif,
        r"\mathtt" => MathVariant::Monospace,
        _ => MathVariant::Normal,
    }
}

fn symbol_node(character: char) -> MathNode {
    if character.is_alphabetic() {
        MathNode::Identifier(character.to_string())
    } else {
        MathNode::Operator(character.to_string())
    }
}

fn unwrap_fences(node: MathNode) -> MathNode {
    match node {
        MathNode::Delimited { body, .. } => *body,
        other => other,
    }
}

fn attach_script(base: MathNode, sub: Option<MathNode>, sup: Option<MathNode>) -> MathNode {
    let limits = match &base {
        MathNode::Operator(text) => text
            .chars()
            .next()
            .is_some_and(|c| LIMIT_SYMBOLS.contains(&c)),
        MathNode::Function(name) => {
            matches!(
                name.as_str(),
                "lim" | "liminf" | "limsup" | "max" | "min" | "sup" | "inf"
            )
        }
        _ => false,
    };
    match base {
        MathNode::UnderOver {
            base,
            under,
            over,
            accent_over,
            accent_under,
        } => MathNode::UnderOver {
            base,
            under: merge_script(under, sub),
            over: merge_script(over, sup),
            accent_over,
            accent_under,
        },
        MathNode::Scripts {
            base,
            subscript,
            superscript,
        } => MathNode::Scripts {
            base,
            subscript: merge_script(subscript, sub),
            superscript: merge_script(superscript, sup),
        },
        other if limits => MathNode::UnderOver {
            base: Box::new(other),
            under: sub.map(Box::new),
            over: sup.map(Box::new),
            accent_over: false,
            accent_under: false,
        },
        other => MathNode::Scripts {
            base: Box::new(other),
            subscript: sub.map(Box::new),
            superscript: sup.map(Box::new),
        },
    }
}

fn merge_script(existing: Option<Box<MathNode>>, new: Option<MathNode>) -> Option<Box<MathNode>> {
    match (existing, new) {
        (Some(existing), Some(new)) => Some(Box::new(MathNode::row(vec![*existing, new]))),
        (Some(existing), None) => Some(existing),
        (None, Some(new)) => Some(Box::new(new)),
        (None, None) => None,
    }
}

/// Write the structure as a linear formula this reader accepts.
pub fn unicode_math_from_ast(node: &MathNode) -> Result<String, MathError> {
    crate::math::latex::bound(node)?;
    let mut out = String::new();
    write_linear(node, &mut out, false)?;
    Ok(out)
}

fn write_linear(node: &MathNode, out: &mut String, after_operand: bool) -> Result<(), MathError> {
    match node {
        MathNode::Number(text) | MathNode::Identifier(text) => {
            if after_operand {
                out.push(' ');
            }
            out.push_str(text);
        }
        MathNode::Operator(text) => out.push_str(text),
        MathNode::Text(text) => {
            out.push_str(r"\text{");
            out.push_str(text);
            out.push('}');
        }
        MathNode::Function(name) => {
            if after_operand {
                out.push(' ');
            }
            out.push_str(name);
        }
        MathNode::Space(em) => out.push_str(space_text(*em)),
        MathNode::Row(nodes) => {
            let mut previous_operand = after_operand;
            for child in nodes {
                write_linear(child, out, previous_operand)?;
                previous_operand = is_term(child);
            }
        }
        MathNode::Fraction {
            numerator,
            denominator,
            bar,
        } => {
            if !*bar {
                out.push_str(r"\binom{");
                write_linear(numerator, out, false)?;
                out.push_str("}{");
                write_linear(denominator, out, false)?;
                out.push('}');
                return Ok(());
            }
            write_argument(numerator, out)?;
            out.push('/');
            write_argument(denominator, out)?;
        }
        MathNode::Sqrt(body) => {
            out.push('\u{221A}');
            out.push('(');
            write_linear(body, out, false)?;
            out.push(')');
        }
        MathNode::Root { index, body } => {
            out.push('\u{221A}');
            out.push('(');
            write_linear(index, out, false)?;
            out.push('&');
            write_linear(body, out, false)?;
            out.push(')');
        }
        MathNode::Scripts {
            base,
            subscript,
            superscript,
        } => {
            write_script_base(base, out, after_operand)?;
            if let Some(subscript) = subscript {
                out.push('_');
                write_argument(subscript, out)?;
            }
            if let Some(superscript) = superscript {
                out.push('^');
                write_argument(superscript, out)?;
            }
        }
        MathNode::UnderOver {
            base, under, over, ..
        } => {
            write_script_base(base, out, after_operand)?;
            if let Some(under) = under {
                out.push('_');
                write_argument(under, out)?;
            }
            if let Some(over) = over {
                out.push('^');
                write_argument(over, out)?;
            }
        }
        MathNode::Accent { base, mark, under } => {
            if *under {
                return Err(MathError::Unsupported(String::from(
                    "a mark below a base has no linear form in this version",
                )));
            }
            out.push_str(accent_command(*mark));
            out.push('{');
            write_linear(base, out, false)?;
            out.push('}');
        }
        MathNode::Delimited { open, close, body } => {
            out.push_str(open);
            write_linear(body, out, false)?;
            out.push_str(close);
        }
        MathNode::Matrix { rows, open, close } => {
            let open = if open.is_empty() { "(" } else { open.as_str() };
            let close = if close.is_empty() {
                ")"
            } else {
                close.as_str()
            };
            out.push_str(open);
            for (row, cells) in rows.iter().enumerate() {
                if row > 0 {
                    out.push('@');
                }
                for (column, cell) in cells.iter().enumerate() {
                    if column > 0 {
                        out.push('&');
                    }
                    write_linear(cell, out, false)?;
                }
            }
            out.push_str(close);
        }
        MathNode::Style {
            variant,
            color,
            background,
            body,
        } => {
            if color.is_some() || background.is_some() {
                return Err(MathError::Unsupported(String::from(
                    "a colour has no linear form in this version",
                )));
            }
            let Some(variant) = variant else {
                return write_linear(body, out, after_operand);
            };
            out.push_str(variant_command(*variant));
            out.push('{');
            write_linear(body, out, false)?;
            out.push('}');
        }
    }
    Ok(())
}

/// Writes a fraction, script or limit argument, with parentheses only
/// where the term would otherwise swallow a neighbour (`1/2` but
/// `1/(x+1)`, `x^2` but `x^(n+1)`).
fn write_argument(node: &MathNode, out: &mut String) -> Result<(), MathError> {
    if is_operand(node) {
        write_linear(node, out, false)
    } else {
        out.push('(');
        write_linear(node, out, false)?;
        out.push(')');
        Ok(())
    }
}

/// Writes the base of a script: a base that is not a single symbol would
/// take only its last term into the script, so it is parenthesised.
fn write_script_base(
    base: &MathNode,
    out: &mut String,
    after_operand: bool,
) -> Result<(), MathError> {
    let bare =
        is_operand(base) || matches!(base, MathNode::Operator(_) | MathNode::Delimited { .. });
    if bare {
        write_linear(base, out, after_operand)
    } else {
        out.push('(');
        write_linear(base, out, false)?;
        out.push(')');
        Ok(())
    }
}

/// Whether a term ends in a value, so that a following symbol needs a
/// space to stay a separate term (`∑_(i=1)^n i`, not `∑_(i=1)^ni`).
fn is_term(node: &MathNode) -> bool {
    is_operand(node)
        || matches!(
            node,
            MathNode::Scripts { .. }
                | MathNode::UnderOver { .. }
                | MathNode::Accent { .. }
                | MathNode::Sqrt(_)
                | MathNode::Root { .. }
                | MathNode::Fraction { .. }
                | MathNode::Delimited { .. }
                | MathNode::Matrix { .. }
                | MathNode::Style { .. }
        )
}

fn is_operand(node: &MathNode) -> bool {
    matches!(
        node,
        MathNode::Number(_) | MathNode::Identifier(_) | MathNode::Function(_)
    )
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
        MathAccent::LeftArrow => r"\vec",
        MathAccent::LeftRightArrow => r"\vec",
        MathAccent::RightHarpoon => r"\vec",
        MathAccent::LeftHarpoon => r"\vec",
        MathAccent::Check | MathAccent::Caron => r"\check",
        MathAccent::Breve => r"\breve",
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
        MathVariant::Fraktur => r"\mathcal",
        MathVariant::BoldFraktur => r"\mathcal",
        MathVariant::SansSerif => r"\mathsf",
        MathVariant::BoldSansSerif => r"\mathsf",
        MathVariant::Monospace => r"\mathtt",
    }
}

#[cfg(test)]
mod tests {
    use crate::math::ast::MathNode;
    use crate::math::error::MathError;
    use crate::math::unicode_math::{ast_from_unicode_math, unicode_math_from_ast};

    fn read(source: &str) -> MathNode {
        ast_from_unicode_math(source).expect("reads")
    }

    #[test]
    fn plain_arithmetic_keeps_its_order() {
        let node = read("2x + 1");
        let MathNode::Row(items) = node else {
            panic!("a row of four terms");
        };
        assert_eq!(items.len(), 4);
        assert!(matches!(&items[0], MathNode::Number(text) if text == "2"));
        assert!(matches!(&items[1], MathNode::Identifier(text) if text == "x"));
        assert!(matches!(&items[2], MathNode::Operator(text) if text == "+"));
        assert!(matches!(&items[3], MathNode::Number(text) if text == "1"));
    }

    #[test]
    fn a_slash_makes_a_fraction() {
        let node = read("1/2");
        let MathNode::Fraction {
            numerator,
            denominator,
            bar,
        } = node
        else {
            panic!("a fraction");
        };
        assert!(matches!(*numerator, MathNode::Number(ref text) if text == "1"));
        assert!(matches!(*denominator, MathNode::Number(ref text) if text == "2"));
        assert!(bar);
    }

    #[test]
    fn a_parenthesised_fraction_drops_its_fences() {
        let node = read("(a+b)/(c+d)");
        let MathNode::Fraction {
            numerator,
            denominator,
            ..
        } = node
        else {
            panic!("a fraction");
        };
        assert!(matches!(*numerator, MathNode::Row(ref items) if items.len() == 3));
        assert!(matches!(*denominator, MathNode::Row(ref items) if items.len() == 3));
    }

    #[test]
    fn scripts_attach_to_the_term_before_them() {
        let node = read("x_i^2");
        let MathNode::Scripts {
            base,
            subscript,
            superscript,
        } = node
        else {
            panic!("scripts");
        };
        assert!(matches!(*base, MathNode::Identifier(ref text) if text == "x"));
        assert!(subscript.is_some());
        assert!(superscript.is_some());
        let group = read("x^(n+1)");
        assert!(matches!(
            group,
            MathNode::Scripts {
                superscript: Some(_),
                ..
            }
        ));
    }

    #[test]
    fn a_root_carries_its_index() {
        let node = read("\u{221A}(3&x)");
        let MathNode::Root { index, body } = node else {
            panic!("a root");
        };
        assert!(matches!(*index, MathNode::Number(ref text) if text == "3"));
        assert!(matches!(*body, MathNode::Identifier(ref text) if text == "x"));
        assert!(matches!(read("\u{221A}(x^2+y^2)"), MathNode::Sqrt(_)));
    }

    #[test]
    fn limits_go_above_and_below_the_large_operator() {
        let node = read("\u{2211}_(i=1)^n i");
        let MathNode::Row(items) = node else {
            panic!("the sum and its body");
        };
        let MathNode::UnderOver {
            base, under, over, ..
        } = &items[0]
        else {
            panic!("limits");
        };
        assert!(matches!(**base, MathNode::Operator(ref text) if text == "\u{2211}"));
        assert!(under.is_some());
        assert!(over.is_some());
    }

    #[test]
    fn an_integral_keeps_its_limits_as_scripts() {
        let node = read("\u{222B}_0^1 x^2 dx");
        let MathNode::Row(items) = node else {
            panic!("the integral and its body");
        };
        assert!(matches!(items[0], MathNode::Scripts { .. }));
    }

    #[test]
    fn a_parenthesised_grid_becomes_a_matrix() {
        let node = read("(a&b@c&d)");
        let MathNode::Matrix { rows, open, close } = node else {
            panic!("a matrix");
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].len(), 2);
        assert_eq!(rows[1].len(), 2);
        assert_eq!(open, "(");
        assert_eq!(close, ")");
    }

    #[test]
    fn text_keeps_its_spaces() {
        let node = read(r"\text{if } x");
        let MathNode::Row(items) = node else {
            panic!("a row");
        };
        assert!(matches!(&items[0], MathNode::Text(text) if text == "if "));
    }

    #[test]
    fn a_linear_formula_round_trips_through_the_writer() {
        for source in [
            "2x + 1",
            "1/2",
            "x^2",
            "x_i^2",
            "\u{221A}(x+1)",
            "\u{2211}_(i=1)^n i",
            "(a&b@c&d)",
            r"\frac{a}{b}",
        ] {
            let first = ast_from_unicode_math(source).expect(source);
            let written = unicode_math_from_ast(&first).expect(source);
            let second = ast_from_unicode_math(&written)
                .unwrap_or_else(|error| panic!("{source} wrote {written:?}: {error}"));
            assert_eq!(first, second, "{source} wrote {written:?}");
        }
    }

    #[test]
    fn unknown_linear_commands_are_reported() {
        let error = ast_from_unicode_math(r"\notacommand{x}").expect_err("unknown");
        assert!(matches!(error, MathError::Unsupported(_)), "{error}");
    }

    #[test]
    fn an_empty_or_unclosed_formula_is_reported() {
        assert!(matches!(ast_from_unicode_math("  "), Err(MathError::Empty)));
        assert!(matches!(
            ast_from_unicode_math("(a+b"),
            Err(MathError::Syntax(_))
        ));
        assert!(matches!(
            ast_from_unicode_math("x^"),
            Err(MathError::Syntax(_))
        ));
    }

    #[test]
    fn a_long_formula_is_refused_before_it_is_read() {
        let long = "x".repeat(crate::math::unicode_math::MAX_UNICODE_MATH_LEN + 1);
        assert!(matches!(
            ast_from_unicode_math(&long),
            Err(MathError::TooLong { .. })
        ));
    }
}
