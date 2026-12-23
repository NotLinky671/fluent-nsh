//! A formula source: what it is, how it is written, how it reads.
//!
//! The source is the document: a [`MathExpression`] is the TeX text a person
//! typed plus the syntax it is written in, and every other form (a layout, a
//! canvas, a saved document) is derived from it and can be thrown away.

use std::fmt;

use nsh_core::prelude::SharedString;

/// The longest source a formula may hold, in bytes. The bound keeps one
/// formula from asking for unbounded parse and layout work; it is the length
/// of the source, not of the document.
pub const MAX_EXPRESSION_LEN: usize = 4096;

/// How a formula source is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MathSyntax {
    /// TeX and LaTeX math, as in `\\frac{a}{b}`: what RaTeX parses, and what
    /// carries over from WinUI 3 and KaTeX documents.
    #[default]
    Latex,
}

impl MathSyntax {
    /// A short name for saving and diagnostics (`"latex"`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Latex => "latex",
        }
    }

    /// The syntax named `name`, if this version knows it.
    pub fn parse_name(name: &str) -> Option<Self> {
        match name {
            "latex" | "tex" | "LaTeX" | "TeX" => Some(Self::Latex),
            _ => None,
        }
    }
}

/// How a formula is set in its line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MathDisplayMode {
    /// In the flow of a line, with limits beside operators and scripts at
    /// text size.
    #[default]
    Inline,
    /// On its own, centred, with limits above and below operators and in
    /// display size.
    Block,
}

impl MathDisplayMode {
    /// A short name for saving (`"inline"` or `"block"`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::Block => "block",
        }
    }

    /// The mode named `name`, if this version knows it.
    pub fn parse_name(name: &str) -> Option<Self> {
        match name {
            "inline" | "Inline" => Some(Self::Inline),
            "block" | "display" | "Block" | "Display" => Some(Self::Block),
            _ => None,
        }
    }

    /// Whether it is set on its own.
    pub fn is_block(self) -> bool {
        self == Self::Block
    }
}

/// A formula source: TeX text, the syntax it is written in and how it is set.
///
/// ```ignore
/// let expression = MathExpression::new(r"\frac{-b \pm \sqrt{b^2 - 4ac}}{2a}")
///     .display_mode(MathDisplayMode::Block);
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MathExpression {
    source: SharedString,
    syntax: MathSyntax,
    display: MathDisplayMode,
}

impl MathExpression {
    /// The formula written in `source` as LaTeX, set inline.
    pub fn new(source: impl Into<SharedString>) -> Self {
        Self {
            source: source.into(),
            syntax: MathSyntax::Latex,
            display: MathDisplayMode::Inline,
        }
    }

    /// The same formula written in `syntax`.
    pub fn syntax(mut self, syntax: MathSyntax) -> Self {
        self.syntax = syntax;
        self
    }

    /// The same formula set inline or on its own.
    pub fn display_mode(mut self, display: MathDisplayMode) -> Self {
        self.display = display;
        self
    }

    /// The source as written.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// The source with the spaces around it removed, which is what is
    /// parsed: the document keeps what the person wrote.
    pub fn trimmed(&self) -> &str {
        self.source.trim()
    }

    /// The syntax it is written in.
    pub fn math_syntax(&self) -> MathSyntax {
        self.syntax
    }

    /// How it is set.
    pub fn mode(&self) -> MathDisplayMode {
        self.display
    }

    /// Whether the source holds nothing but spaces.
    pub fn is_empty(&self) -> bool {
        self.trimmed().is_empty()
    }

    /// The source as plain text, with the delimiters a reader expects:
    /// `$...$` inline, `$$...$$` on its own. This is what a formula projects
    /// into copied text and into a document exported without math.
    pub fn plain_text(&self) -> String {
        if self.display.is_block() {
            format!("$${}$$", self.source)
        } else {
            format!("${}$", self.source)
        }
    }
}

impl Default for MathExpression {
    fn default() -> Self {
        Self::new("")
    }
}

impl From<&'static str> for MathExpression {
    fn from(source: &'static str) -> Self {
        Self::new(source)
    }
}

impl From<String> for MathExpression {
    fn from(source: String) -> Self {
        Self::new(source)
    }
}

impl From<SharedString> for MathExpression {
    fn from(source: SharedString) -> Self {
        Self::new(source)
    }
}

impl fmt::Display for MathExpression {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.display {
            MathDisplayMode::Inline => write!(f, "${}$", self.source),
            MathDisplayMode::Block => write!(f, "$${}$$", self.source),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_source_is_what_is_written() {
        let expression = MathExpression::new(" x^2 ");
        assert_eq!(expression.source(), " x^2 ");
        assert_eq!(expression.trimmed(), "x^2");
        assert!(!expression.is_empty());
        assert!(MathExpression::new("  ").is_empty());
    }

    #[test]
    fn display_mode_changes_the_plain_text() {
        let inline = MathExpression::new("x").plain_text();
        let block = MathExpression::new("x")
            .display_mode(MathDisplayMode::Block)
            .plain_text();
        assert_eq!(inline, "$x$");
        assert_eq!(block, "$$x$$");
    }

    #[test]
    fn the_syntax_and_mode_round_trip_through_their_names() {
        assert_eq!(
            MathSyntax::parse_name(MathSyntax::Latex.as_str()),
            Some(MathSyntax::Latex)
        );
        for mode in [MathDisplayMode::Inline, MathDisplayMode::Block] {
            assert_eq!(MathDisplayMode::parse_name(mode.as_str()), Some(mode));
        }
        assert_eq!(MathDisplayMode::parse_name("nope"), None);
    }
}
