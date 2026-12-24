//! The math structure that LaTeX, UnicodeMath and MathML all map onto.
//!
//! A [`MathExpression`](crate::math::MathExpression) keeps the source a person
//! wrote; [`MathNode`] is the structure that source means. Every conversion in
//! this module goes through it, so one place decides what a fraction or an
//! integral *is*, and the three formats agree instead of each carrying its own
//! idea of the formula.
//!
//! The structure is deliberately small: it holds what the typesetter and the
//! three formats need, not the whole of any one of them. Anything a format
//! carries that this structure cannot hold is reported as
//! [`MathError::Unsupported`](crate::math::MathError::Unsupported) rather than
//! dropped, so a conversion never quietly loses part of a formula.

use std::fmt;

/// The most pieces a formula structure may hold, across every syntax.
pub const MAX_AST_NODES: usize = 4096;

/// How deep a formula structure may nest.
pub const MAX_AST_DEPTH: usize = 64;

/// The longest TeX a structure may be written out as, in bytes.
pub const MAX_LATEX_LEN: usize = 65_536;

/// How a face is drawn for a run of the formula (`mathvariant` in MathML).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MathVariant {
    /// Upright, as in `\mathrm`.
    Normal,
    /// Bold upright, as in `\mathbf`.
    Bold,
    /// Italic, as in `\mathit`.
    Italic,
    /// Bold italic, as in `\boldsymbol`.
    BoldItalic,
    /// Blackboard bold, as in `\mathbb`.
    DoubleStruck,
    /// Calligraphic, as in `\mathcal`.
    Script,
    /// Bold calligraphic.
    BoldScript,
    /// Fraktur, as in `\mathfrak`.
    Fraktur,
    /// Bold fraktur.
    BoldFraktur,
    /// Sans serif upright, as in `\mathsf`.
    SansSerif,
    /// Bold sans serif.
    BoldSansSerif,
    /// Monospaced, as in `\mathtt`.
    Monospace,
}

impl MathVariant {
    /// The MathML `mathvariant` name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Bold => "bold",
            Self::Italic => "italic",
            Self::BoldItalic => "bold-italic",
            Self::DoubleStruck => "double-struck",
            Self::Script => "script",
            Self::BoldScript => "bold-script",
            Self::Fraktur => "fraktur",
            Self::BoldFraktur => "bold-fraktur",
            Self::SansSerif => "sans-serif",
            Self::BoldSansSerif => "bold-sans-serif",
            Self::Monospace => "monospace",
        }
    }

    /// The variant MathML names `name`, if this version knows it.
    pub fn parse_name(name: &str) -> Option<Self> {
        Some(match name.trim() {
            "normal" => Self::Normal,
            "bold" => Self::Bold,
            "italic" => Self::Italic,
            "bold-italic" => Self::BoldItalic,
            "double-struck" => Self::DoubleStruck,
            "script" => Self::Script,
            "bold-script" => Self::BoldScript,
            "fraktur" => Self::Fraktur,
            "bold-fraktur" => Self::BoldFraktur,
            "sans-serif" => Self::SansSerif,
            "bold-sans-serif" => Self::BoldSansSerif,
            "monospace" => Self::Monospace,
            _ => return None,
        })
    }
}

/// An accent mark set over (or under) a base.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MathAccent {
    /// A hat, `^`.
    Hat,
    /// A wide hat.
    WideHat,
    /// A tilde.
    Tilde,
    /// A wide tilde.
    WideTilde,
    /// A bar.
    Bar,
    /// A dot.
    Dot,
    /// Two dots.
    DoubleDot,
    /// A right arrow, as in `\vec`.
    RightArrow,
    /// A left arrow.
    LeftArrow,
    /// A left-right arrow.
    LeftRightArrow,
    /// A right harpoon.
    RightHarpoon,
    /// A left harpoon.
    LeftHarpoon,
    /// A check.
    Check,
    /// A breve.
    Breve,
    /// A caron.
    Caron,
    /// A circle.
    Circle,
    /// A ring above.
    Ring,
    /// A diaeresis.
    Diaeresis,
}

impl MathAccent {
    /// The mark as a character, for MathML and for a reader.
    pub fn char(self) -> char {
        match self {
            Self::Hat | Self::WideHat => '\u{02C6}',
            Self::Tilde | Self::WideTilde => '\u{02DC}',
            Self::Bar => '\u{00AF}',
            Self::Dot => '\u{02D9}',
            Self::DoubleDot => '\u{00A8}',
            Self::RightArrow => '\u{2192}',
            Self::LeftArrow => '\u{2190}',
            Self::LeftRightArrow => '\u{2194}',
            Self::RightHarpoon => '\u{21C0}',
            Self::LeftHarpoon => '\u{21BC}',
            Self::Check => '\u{02C7}',
            Self::Breve => '\u{02D8}',
            Self::Caron => '\u{02C7}',
            Self::Circle => '\u{02DA}',
            Self::Ring => '\u{02DA}',
            Self::Diaeresis => '\u{00A8}',
        }
    }
}

/// A node of the shared math structure.
///
/// The variants cover the structures WinUI's math mode, MathML Core and the
/// UnicodeMath subset in this crate all need. Big operators are ordinary
/// operators with [`MathNode::UnderOver`] or [`MathNode::Scripts`] around them,
/// because where their limits go is a matter of layout, not of structure.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum MathNode {
    /// A number, set upright: `2`, `3.5`.
    Number(String),
    /// An identifier, set italic when it is one character: `x`, `\alpha`.
    Identifier(String),
    /// An operator or relation: `+`, `=`, `\u{2208}`.
    Operator(String),
    /// Literal text, set upright with its spaces: `\text{if }`.
    Text(String),
    /// A named function set upright: `sin`, `lim`, `log`.
    Function(String),
    /// A gap, in `em`.
    Space(f64),
    /// A run of nodes set one after another.
    Row(Vec<MathNode>),
    /// A fraction. `bar` is false for a binomial coefficient.
    Fraction {
        /// Above the line.
        numerator: Box<MathNode>,
        /// Below the line.
        denominator: Box<MathNode>,
        /// Whether the line is drawn.
        bar: bool,
    },
    /// A square root of `body`.
    Sqrt(Box<MathNode>),
    /// A root of `body`, with `index` as the degree.
    Root {
        /// The degree.
        index: Box<MathNode>,
        /// What is under the radical.
        body: Box<MathNode>,
    },
    /// A base with a script or two.
    Scripts {
        /// The base.
        base: Box<MathNode>,
        /// The subscript.
        subscript: Option<Box<MathNode>>,
        /// The superscript.
        superscript: Option<Box<MathNode>>,
    },
    /// A base with something above, below or both: limits, accents, bars.
    UnderOver {
        /// The base.
        base: Box<MathNode>,
        /// Below the base.
        under: Option<Box<MathNode>>,
        /// Above the base.
        over: Option<Box<MathNode>>,
        /// The mark above is an accent rather than a limit.
        accent_over: bool,
        /// The mark below is an accent rather than a limit.
        accent_under: bool,
    },
    /// A base with an accent mark, kept apart from limits so that LaTeX and
    /// MathML agree on which command and which attribute it is.
    Accent {
        /// The base.
        base: Box<MathNode>,
        /// The mark.
        mark: MathAccent,
        /// Whether the mark sits below the base.
        under: bool,
    },
    /// A body between scalable fences: `\left( ... \right)`.
    Delimited {
        /// The opening fence.
        open: String,
        /// The closing fence.
        close: String,
        /// What is between them.
        body: Box<MathNode>,
    },
    /// A grid of cells, with or without fences.
    Matrix {
        /// Rows of cells.
        rows: Vec<Vec<MathNode>>,
        /// The opening fence, empty when there is none.
        open: String,
        /// The closing fence, empty when there is none.
        close: String,
    },
    /// A run set in another face, colour or size.
    Style {
        /// The face.
        variant: Option<MathVariant>,
        /// The ink, as `#RRGGBB`.
        color: Option<String>,
        /// The fill behind the run, as `#RRGGBB`.
        background: Option<String>,
        /// What is set.
        body: Box<MathNode>,
    },
}

impl MathNode {
    /// A row of `nodes`, with an empty row for nothing and a row of one
    /// item collapsed to that item: grouping that carries no meaning does not
    /// survive into the structure.
    pub fn row(nodes: Vec<MathNode>) -> Self {
        let mut kept = Vec::with_capacity(nodes.len());
        for node in nodes {
            match node {
                MathNode::Row(inner) => kept.extend(inner),
                other => kept.push(other),
            }
        }
        match kept.len() {
            0 => MathNode::Row(Vec::new()),
            1 => kept.pop().expect("one node"),
            _ => MathNode::Row(kept),
        }
    }

    /// A row even when it holds one item, for places that need a container.
    pub fn row_kept(nodes: Vec<MathNode>) -> Self {
        MathNode::Row(nodes)
    }

    /// Whether this is an empty row.
    pub fn is_empty_row(&self) -> bool {
        matches!(self, MathNode::Row(nodes) if nodes.is_empty())
    }

    /// The nodes of this value, seen as a row: anything else is a row of one.
    pub fn as_row(&self) -> &[MathNode] {
        match self {
            MathNode::Row(nodes) => nodes.as_slice(),
            other => std::slice::from_ref(other),
        }
    }

    /// The number of nodes in this subtree, this one included.
    pub fn node_count(&self) -> usize {
        1 + self
            .children()
            .iter()
            .map(|child| child.node_count())
            .sum::<usize>()
    }

    /// How deep the subtree goes, this node counting as one.
    pub fn depth(&self) -> usize {
        1 + self
            .children()
            .iter()
            .map(|child| child.depth())
            .max()
            .unwrap_or(0)
    }

    /// The direct children of this node.
    pub fn children(&self) -> Vec<&MathNode> {
        match self {
            Self::Row(nodes) => nodes.iter().collect(),
            Self::Fraction {
                numerator,
                denominator,
                ..
            } => vec![numerator.as_ref(), denominator.as_ref()],
            Self::Sqrt(body) => vec![body.as_ref()],
            Self::Root { index, body } => vec![index.as_ref(), body.as_ref()],
            Self::Scripts {
                base,
                subscript,
                superscript,
            } => {
                let mut children = vec![base.as_ref()];
                if let Some(subscript) = subscript {
                    children.push(subscript.as_ref());
                }
                if let Some(superscript) = superscript {
                    children.push(superscript.as_ref());
                }
                children
            }
            Self::UnderOver {
                base, under, over, ..
            } => {
                let mut children = vec![base.as_ref()];
                if let Some(under) = under {
                    children.push(under.as_ref());
                }
                if let Some(over) = over {
                    children.push(over.as_ref());
                }
                children
            }
            Self::Accent { base, .. } => vec![base.as_ref()],
            Self::Delimited { body, .. } => vec![body.as_ref()],
            Self::Matrix { rows, .. } => rows.iter().flatten().collect(),
            Self::Style { body, .. } => vec![body.as_ref()],
            Self::Number(_)
            | Self::Identifier(_)
            | Self::Operator(_)
            | Self::Text(_)
            | Self::Function(_)
            | Self::Space(_) => Vec::new(),
        }
    }

    /// The characters this structure reads as, without layout: `a/b` for a
    /// fraction, `\u{221A}(x)` for a root. Used for accessible labels and for
    /// text that has to keep a readable trace of the formula.
    pub fn plain(&self) -> String {
        let mut out = String::new();
        self.write_plain(&mut out);
        out
    }

    fn write_plain(&self, out: &mut String) {
        match self {
            Self::Number(text) | Self::Identifier(text) | Self::Operator(text) => {
                out.push_str(text)
            }
            Self::Text(text) | Self::Function(text) => out.push_str(text),
            Self::Space(_) => out.push(' '),
            Self::Row(nodes) => {
                for node in nodes {
                    node.write_plain(out);
                }
            }
            Self::Fraction {
                numerator,
                denominator,
                ..
            } => {
                numerator.write_plain(out);
                out.push('/');
                denominator.write_plain(out);
            }
            Self::Sqrt(body) => {
                out.push('\u{221A}');
                out.push('(');
                body.write_plain(out);
                out.push(')');
            }
            Self::Root { index, body } => {
                index.write_plain(out);
                out.push('\u{221A}');
                out.push('(');
                body.write_plain(out);
                out.push(')');
            }
            Self::Scripts {
                base,
                subscript,
                superscript,
            } => {
                base.write_plain(out);
                if let Some(subscript) = subscript {
                    out.push('_');
                    subscript.write_plain(out);
                }
                if let Some(superscript) = superscript {
                    out.push('^');
                    superscript.write_plain(out);
                }
            }
            Self::UnderOver {
                base, under, over, ..
            } => {
                base.write_plain(out);
                if let Some(under) = under {
                    out.push('_');
                    under.write_plain(out);
                }
                if let Some(over) = over {
                    out.push('^');
                    over.write_plain(out);
                }
            }
            Self::Accent { base, mark, under } => {
                if *under {
                    out.push('_');
                }
                out.push(mark.char());
                base.write_plain(out);
            }
            Self::Delimited { open, close, body } => {
                out.push_str(fence_text(open));
                body.write_plain(out);
                out.push_str(fence_text(close));
            }
            Self::Matrix { rows, open, close } => {
                out.push_str(fence_text(open));
                for (row, cells) in rows.iter().enumerate() {
                    if row > 0 {
                        out.push_str("; ");
                    }
                    for (cell, node) in cells.iter().enumerate() {
                        if cell > 0 {
                            out.push_str(", ");
                        }
                        node.write_plain(out);
                    }
                }
                out.push_str(fence_text(close));
            }
            Self::Style { body, .. } => body.write_plain(out),
        }
    }
}

/// A fence as a person would see it: the empty TeX fences `.` and `\emptyset`
/// read as nothing, and a vertical bar reads as itself.
pub fn fence_text(fence: &str) -> &str {
    match fence {
        "." | "" => "",
        other => other,
    }
}

impl fmt::Display for MathNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.plain())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_of_one_collapses_and_an_empty_row_survives() {
        assert_eq!(MathNode::row(Vec::new()), MathNode::Row(Vec::new()));
        assert_eq!(
            MathNode::row(vec![MathNode::Number(String::from("1"))]),
            MathNode::Number(String::from("1"))
        );
        let nested = MathNode::row(vec![MathNode::row(vec![
            MathNode::Number(String::from("1")),
            MathNode::Number(String::from("2")),
        ])]);
        assert_eq!(nested.as_row().len(), 2);
    }

    #[test]
    fn the_node_count_and_depth_follow_the_structure() {
        let node = MathNode::Fraction {
            numerator: Box::new(MathNode::Number(String::from("1"))),
            denominator: Box::new(MathNode::Sqrt(Box::new(MathNode::Identifier(
                String::from("x"),
            )))),
            bar: true,
        };
        assert_eq!(node.node_count(), 4);
        assert_eq!(node.depth(), 3);
    }

    #[test]
    fn plain_text_keeps_the_math_meaning() {
        let node = MathNode::Fraction {
            numerator: Box::new(MathNode::Row(vec![
                MathNode::Identifier(String::from("a")),
                MathNode::Operator(String::from("+")),
                MathNode::Identifier(String::from("b")),
            ])),
            denominator: Box::new(MathNode::Number(String::from("2"))),
            bar: true,
        };
        assert_eq!(node.plain(), "a+b/2");
    }

    #[test]
    fn variants_round_trip_through_their_names() {
        for variant in [
            MathVariant::Normal,
            MathVariant::Bold,
            MathVariant::DoubleStruck,
            MathVariant::Monospace,
        ] {
            assert_eq!(MathVariant::parse_name(variant.as_str()), Some(variant));
        }
        assert_eq!(MathVariant::parse_name("wonky"), None);
    }
}
