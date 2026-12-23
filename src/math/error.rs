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
}

impl MathError {
    /// One line for a person, without the whole document.
    pub fn message(&self) -> String {
        match self {
            Self::Empty => String::from("the formula is empty"),
            Self::TooLong { len, max } => format!("{len} bytes is over the {max} byte limit"),
            Self::Syntax(message) => message.clone(),
            Self::Layout(message) => message.clone(),
        }
    }
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for MathError {}
