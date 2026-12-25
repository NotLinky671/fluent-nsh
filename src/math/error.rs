//! Why a formula did not lay out.

use std::fmt;

/// Why a formula did not lay out. A failed formula keeps its source: the
/// control shows a readable fallback and the document keeps the TeX.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MathError {
    /// The expression is empty (or only spaces).
    Empty,
    /// The expression is longer than [`MAX_EXPRESSION_LEN`](crate::math::MAX_EXPRESSION_LEN)
    /// bytes, which bounds the work one formula can ask for.
    TooLong {
        /// The length in bytes.
        len: usize,
        /// The limit.
        max: usize,
    },
    /// The source is not valid math: unbalanced braces or environments, an
    /// unknown command, a missing argument.
    Syntax(String),
    /// The source parsed, but its layout cannot be drawn at a sane size: too
    /// many items, or a size that is not finite.
    Layout(String),
    /// The formula holds something this version cannot carry into another
    /// syntax, so the conversion stops instead of dropping part of it.
    Unsupported(String),
    /// The formula is past a size bound (nodes, nesting or written length),
    /// so the work it would ask for is refused.
    TooComplex(String),
    /// A math-only operation was asked for while the session's math mode is
    /// off. WinUI reports `E_INVALIDARG` for these; this version names them.
    ModeOff,
}

impl MathError {
    /// One line for a person, without the whole document.
    pub fn message(&self) -> String {
        match self {
            Self::Empty => String::from("the formula is empty"),
            Self::TooLong { len, max } => format!("{len} bytes is over the {max} byte limit"),
            Self::Syntax(message) => message.clone(),
            Self::Layout(message) => message.clone(),
            Self::Unsupported(message) => message.clone(),
            Self::TooComplex(message) => message.clone(),
            Self::ModeOff => String::from("math mode is off"),
        }
    }
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for MathError {}
