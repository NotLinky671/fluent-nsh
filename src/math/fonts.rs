//! The KaTeX fonts formulas are drawn with.
//!
//! The fonts ship inside NSH (`nsh_base::MATH_FONTS`, a zstd-compressed pack
//! of the 19 KaTeX OpenType fonts) and are decoded here once per process, so
//! a formula never needs a math font installed and looks the same on every
//! platform. The pack's licence is the SIL Open Font License 1.1, which
//! allows redistribution with this attribution; see
//! `docs/controls/math-block.md`.

use std::{collections::HashMap, sync::OnceLock};

use ratex_font::FontId;
use skrifa::{
    FontRef, GlyphId, MetadataProvider as _,
    charmap::Charmap,
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlineGlyphCollection, OutlinePen},
    raw::TableProvider as _,
};

/// The KaTeX fonts, in the order of the pack NSH ships.
pub(crate) const FONTS: [(FontId, &str); 19] = [
    (FontId::AmsRegular, "AMS-Regular"),
    (FontId::CaligraphicRegular, "Caligraphic-Regular"),
    (FontId::FrakturRegular, "Fraktur-Regular"),
    (FontId::FrakturBold, "Fraktur-Bold"),
    (FontId::MainBold, "Main-Bold"),
    (FontId::MainBoldItalic, "Main-BoldItalic"),
    (FontId::MainItalic, "Main-Italic"),
    (FontId::MainRegular, "Main-Regular"),
    (FontId::MathBoldItalic, "Math-BoldItalic"),
    (FontId::MathItalic, "Math-Italic"),
    (FontId::SansSerifBold, "SansSerif-Bold"),
    (FontId::SansSerifItalic, "SansSerif-Italic"),
    (FontId::SansSerifRegular, "SansSerif-Regular"),
    (FontId::ScriptRegular, "Script-Regular"),
    (FontId::Size1Regular, "Size1-Regular"),
    (FontId::Size2Regular, "Size2-Regular"),
    (FontId::Size3Regular, "Size3-Regular"),
    (FontId::Size4Regular, "Size4-Regular"),
    (FontId::TypewriterRegular, "Typewriter-Regular"),
];

/// A KaTeX font, read for its glyph outlines.
pub(crate) struct Face {
    charmap: Charmap<'static>,
    outlines: OutlineGlyphCollection<'static>,
    units_per_em: u16,
}

impl Face {
    fn parse(bytes: &'static [u8]) -> Option<Self> {
        let font = FontRef::new(bytes).ok()?;
        Some(Self {
            charmap: font.charmap(),
            outlines: font.outline_glyphs(),
            units_per_em: font.head().ok()?.units_per_em(),
        })
    }

    /// The glyph that draws `ch` in this font.
    pub(crate) fn glyph(&self, ch: char) -> Option<GlyphId> {
        self.charmap.map(ch)
    }

    /// Font units per em.
    pub(crate) fn units_per_em(&self) -> u16 {
        self.units_per_em
    }

    /// Draws `glyph`'s outline, in font units, into `pen`.
    pub(crate) fn outline(&self, glyph: GlyphId, pen: &mut impl OutlinePen) {
        if let Some(outline) = self.outlines.get(glyph) {
            let settings = DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
            // A glyph that fails to draw is left out: the rest of the formula
            // still shows, and nothing is logged per repaint.
            let _ = outline.draw(settings, pen);
        }
    }
}

/// The pack as NSH ships it: each font's length (`u32`, little endian) then
/// its bytes, in the order of [`FONTS`].
fn pack() -> &'static [u8] {
    nsh_base::MATH_FONTS
}

/// The faces, decoded on the first formula and kept for the process: the
/// outlines borrow the decoded buffer, so it is leaked once.
fn faces() -> &'static HashMap<FontId, Face> {
    static FACES: OnceLock<HashMap<FontId, Face>> = OnceLock::new();
    FACES.get_or_init(|| {
        let Ok(pack) = zstd::decode_all(pack()) else {
            return HashMap::new();
        };
        let mut rest: &'static [u8] = Vec::leak(pack);
        let mut faces = HashMap::new();
        for (id, _) in FONTS {
            let Some((len, tail)) = rest.split_first_chunk::<4>() else {
                break;
            };
            let len = u32::from_le_bytes(*len) as usize;
            let Some((bytes, tail)) = (len <= tail.len()).then(|| tail.split_at(len)) else {
                break;
            };
            rest = tail;
            if let Some(face) = Face::parse(bytes) {
                faces.insert(id, face);
            }
        }
        faces
    })
}

/// The face a display list names (`"Main-Regular"`, ...).
pub(crate) fn face(font: &str) -> Option<&'static Face> {
    faces().get(&FontId::parse(font)?)
}

/// How many of the KaTeX fonts decoded: 19 once the pack is read, 0 if it
/// could not be decoded at all.
pub fn math_fonts_loaded() -> usize {
    faces().len()
}

/// Whether `font` decoded.
pub fn math_font_loaded(font: &str) -> bool {
    face(font).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_katex_font_decodes() {
        assert_eq!(math_fonts_loaded(), FONTS.len());
        for (_, name) in FONTS {
            assert!(math_font_loaded(name), "{name}");
        }
    }

    #[test]
    fn an_unknown_font_has_no_face() {
        assert!(face("No-Such-Font").is_none());
    }
}
