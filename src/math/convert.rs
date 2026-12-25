//! Reading and writing the three formula syntaxes this crate knows.
//!
//! A formula in a document is stored as its LaTeX source, because that is what
//! the typesetter reads and what stays correct when the layout changes. Users
//! type other syntaxes though: WinUI's math mode takes the linear UnicodeMath
//! encoding, and documents exchanged with other software carry MathML. The
//! conversions here go through the one shared structure, so a formula written
//! as MathML renders through the same layout and drawing as one typed as TeX.
//!
//! Nothing here keeps a second copy of a formula: [`crate::math::MathExpression`]
//! stays the single document form, and the other syntaxes are read on the way
//! in and written on the way out.

use crate::math::ast::MathNode;
use crate::math::error::MathError;
use crate::math::expression::MathDisplayMode;
use crate::math::latex::{ast_from_latex, latex_from_ast};
use crate::math::mathml::{ast_from_mathml, mathml_from_ast};
use crate::math::unicode_math::{ast_from_unicode_math, unicode_math_from_ast};

/// The syntaxes a formula can be read from or written to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MathInputSyntax {
    /// TeX, the form a document stores.
    #[default]
    Latex,
    /// The linear encoding Unicode Technical Note #28 describes, which WinUI's
    /// math mode converts as you type.
    UnicodeMath,
    /// MathML 3.
    MathMl,
}

impl MathInputSyntax {
    /// The stable name used in documents and settings.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Latex => "latex",
            Self::UnicodeMath => "unicodemath",
            Self::MathMl => "mathml",
        }
    }

    /// Read a stable name back, accepting the spellings people write.
    pub fn parse_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "latex" | "tex" => Some(Self::Latex),
            "unicodemath" | "unicode-math" | "linear" | "utn28" => Some(Self::UnicodeMath),
            "mathml" | "mathml3" => Some(Self::MathMl),
            _ => None,
        }
    }
}

/// A formula read from one syntax, ready to store as TeX.
#[derive(Clone, Debug, PartialEq)]
pub struct MathInput {
    /// The shared structure the reader produced.
    pub ast: MathNode,
    /// The TeX form a document stores and the typesetter reads.
    pub latex: String,
    /// The display mode the source asked for, inline unless it said otherwise.
    pub display: MathDisplayMode,
}

/// Read a formula from any syntax into its shared structure and TeX form.
pub fn read_math_input(source: &str, syntax: MathInputSyntax) -> Result<MathInput, MathError> {
    let (ast, display) = match syntax {
        MathInputSyntax::Latex => (ast_from_latex(source)?, MathDisplayMode::Inline),
        MathInputSyntax::UnicodeMath => (ast_from_unicode_math(source)?, MathDisplayMode::Inline),
        MathInputSyntax::MathMl => {
            let document = ast_from_mathml(source)?;
            (document.node, document.display)
        }
    };
    let latex = latex_from_ast(&ast)?;
    Ok(MathInput {
        ast,
        latex,
        display,
    })
}

/// Write the shared structure in one syntax.
pub fn write_math_input(
    node: &MathNode,
    syntax: MathInputSyntax,
    display: MathDisplayMode,
) -> Result<String, MathError> {
    match syntax {
        MathInputSyntax::Latex => latex_from_ast(node),
        MathInputSyntax::UnicodeMath => unicode_math_from_ast(node),
        MathInputSyntax::MathMl => mathml_from_ast(node, display),
    }
}

#[cfg(test)]
mod tests {
    use crate::math::convert::{MathInputSyntax, read_math_input, write_math_input};
    use crate::math::expression::MathDisplayMode;

    #[test]
    fn a_linear_formula_becomes_tex() {
        let input = read_math_input("1/2", MathInputSyntax::UnicodeMath).expect("reads");
        assert_eq!(input.latex, r"\frac{1}{2}");
        assert_eq!(input.display, MathDisplayMode::Inline);
    }

    #[test]
    fn mathml_carries_its_display_mode_and_becomes_tex() {
        let source = r#"<math xmlns="http://www.w3.org/1998/Math/MathML" display="block"><msqrt><mi>x</mi></msqrt></math>"#;
        let input = read_math_input(source, MathInputSyntax::MathMl).expect("reads");
        assert_eq!(input.latex, r"\sqrt{x}");
        assert_eq!(input.display, MathDisplayMode::Block);
    }

    #[test]
    fn every_syntax_writes_and_reads_back() {
        for source in crate::math::test_sources::REQUIRED {
            let tex = read_math_input(source, MathInputSyntax::Latex).expect(source);
            for syntax in [
                MathInputSyntax::Latex,
                MathInputSyntax::UnicodeMath,
                MathInputSyntax::MathMl,
            ] {
                let written = write_math_input(&tex.ast, syntax, tex.display)
                    .unwrap_or_else(|error| panic!("{source} as {}: {error}", syntax.as_str()));
                let back = read_math_input(&written, syntax)
                    .unwrap_or_else(|error| panic!("{source} wrote {written}: {error}"));
                assert_eq!(
                    back.ast,
                    tex.ast,
                    "{source} as {} wrote {written}",
                    syntax.as_str()
                );
            }
        }
    }

    #[test]
    fn the_names_round_trip() {
        for syntax in [
            MathInputSyntax::Latex,
            MathInputSyntax::UnicodeMath,
            MathInputSyntax::MathMl,
        ] {
            assert_eq!(MathInputSyntax::parse_name(syntax.as_str()), Some(syntax));
        }
        assert_eq!(
            MathInputSyntax::parse_name("TeX"),
            Some(MathInputSyntax::Latex)
        );
        assert_eq!(MathInputSyntax::parse_name("nonsense"), None);
    }
}
