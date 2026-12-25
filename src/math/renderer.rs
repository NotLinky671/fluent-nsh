//! Drawing a laid-out formula into an NSH canvas painter.
//!
//! One formula is a few hundred path commands, so it is drawn once into a
//! [`Painter`] and the element reuses it. Nothing here knows about controls or
//! documents: a layout plus a size and a colour goes in, a painter comes out.

use nsh_core::SvgPaint;
use nsh_core::prelude::*;
use ratex_font::FontId;
use ratex_types::{Color as TexColor, DisplayItem, PathCommand};
use skrifa::{GlyphId, outline::OutlinePen};

use super::fonts::{Face, face};
use super::layout::MathLayout;

/// Records a glyph outline as canvas path commands: from font units (y up) to
/// points (y down), `scale` points per unit, offset by the glyph origin.
struct Outline<'a> {
    painter: &'a mut Painter,
    x: f32,
    y: f32,
    scale: f32,
}

impl Outline<'_> {
    fn at(&self, x: f32, y: f32) -> Point<Points> {
        point(px(self.x + x * self.scale), px(self.y - y * self.scale))
    }
}

impl OutlinePen for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let to = self.at(x, y);
        *self.painter = std::mem::take(self.painter).move_to(to.x.0, to.y.0);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let to = self.at(x, y);
        *self.painter = std::mem::take(self.painter).line_to(to.x.0, to.y.0);
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        let (control, to) = (self.at(cx, cy), self.at(x, y));
        *self.painter = std::mem::take(self.painter).quadratic_curve_to(control, to);
    }

    fn curve_to(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) {
        let (c1, c2, to) = (self.at(c1x, c1y), self.at(c2x, c2y), self.at(x, y));
        *self.painter = std::mem::take(self.painter).bezier_curve_to(c1, c2, to);
    }

    fn close(&mut self) {
        *self.painter = std::mem::take(self.painter).close_path();
    }
}

/// The paint an item asks for. TeX black is the document's ink, so it becomes
/// the canvas `currentColor` and follows the theme; an explicit `\\color{...}`
/// keeps its own colour.
fn paint(painter: Painter, color: TexColor) -> Painter {
    if color == TexColor::BLACK {
        painter.fill_style_from_view(SvgPaint::CurrentColor)
    } else {
        painter.fill_style(Hsla::from(Rgba {
            r: color.r,
            g: color.g,
            b: color.b,
            a: color.a,
        }))
    }
}

/// A formula laid out at `size` points per em, drawn into a painter whose
/// top is the box top. The canvas it goes in must be `size`-scaled too: this
/// is where `layout.size_at(size)` comes from.
pub fn draw(layout: &MathLayout, size: f32) -> Painter {
    let mut painter = Painter::new();
    let pt = |value: f64| value as f32 * size;
    let top = layout.top_at(size);
    for item in &layout.list.items {
        painter = match item {
            DisplayItem::GlyphPath {
                x,
                y,
                scale,
                font,
                char_code,
                color,
            } => {
                let Some(face) = face(font) else {
                    // A font that did not decode leaves its glyphs out; the
                    // rest of the formula still draws.
                    continue;
                };
                let id = FontId::parse(font).unwrap_or(FontId::MainRegular);
                let glyph = ratex_font::katex_ttf_glyph_char(id, *char_code);
                let Some(glyph) = face.glyph(glyph) else {
                    continue;
                };
                let mut painter = paint(painter, *color).begin_path();
                draw_glyph(
                    face,
                    glyph,
                    &mut painter,
                    pt(*x),
                    top + pt(*y),
                    size * *scale as f32 / f32::from(face.units_per_em()),
                );
                painter.fill()
            }
            DisplayItem::Line {
                x,
                y,
                width,
                thickness,
                color,
                ..
            } => {
                // At least a hairline, centred on the rule.
                let thickness = pt(*thickness).max(1.0);
                paint(painter, *color).fill_rect(
                    pt(*x),
                    top + pt(*y) - thickness / 2.0,
                    pt(*width),
                    thickness,
                )
            }
            DisplayItem::Rect {
                x,
                y,
                width,
                height,
                color,
            } => paint(painter, *color).fill_rect(pt(*x), top + pt(*y), pt(*width), pt(*height)),
            DisplayItem::Path {
                x,
                y,
                commands,
                fill,
                color,
            } => {
                let (ox, oy) = (pt(*x), top + pt(*y));
                let at = |x: f64, y: f64| point(px(ox + pt(x)), px(oy + pt(y)));
                let mut path = paint(painter, *color).begin_path();
                for command in commands {
                    path = match *command {
                        PathCommand::MoveTo { x, y } => {
                            let to = at(x, y);
                            path.move_to(to.x.0, to.y.0)
                        }
                        PathCommand::LineTo { x, y } => {
                            let to = at(x, y);
                            path.line_to(to.x.0, to.y.0)
                        }
                        PathCommand::QuadTo { x1, y1, x, y } => {
                            path.quadratic_curve_to(at(x1, y1), at(x, y))
                        }
                        PathCommand::CubicTo {
                            x1,
                            y1,
                            x2,
                            y2,
                            x,
                            y,
                        } => path.bezier_curve_to(at(x1, y1), at(x2, y2), at(x, y)),
                        PathCommand::Close => path.close_path(),
                    };
                }
                if *fill {
                    path.fill()
                } else {
                    // Radical signs and stretchy delimiters are strokes traced
                    // from the KaTeX metrics; KaTeX scales the stroke with the
                    // formula.
                    path.stroke_style_from_view(SvgPaint::CurrentColor)
                        .line_width((size * 0.04).max(1.0))
                        .stroke()
                }
            }
        };
    }
    painter
}

fn draw_glyph(face: &Face, glyph: GlyphId, painter: &mut Painter, x: f32, y: f32, scale: f32) {
    let mut outline = Outline {
        painter,
        x,
        y,
        scale,
    };
    face.outline(glyph, &mut outline);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::{MathDisplayMode, MathExpression, typeset};

    fn painter_for(source: &str, size: f32) -> (MathLayout, Painter) {
        let layout = typeset(
            &MathExpression::new(source.to_owned()),
            MathDisplayMode::Block,
        )
        .unwrap();
        let painter = draw(&layout, size);
        (layout, painter)
    }

    #[test]
    fn a_formula_draws_something() {
        let (layout, painter) = painter_for("E = mc^2", 20.0);
        assert!(!layout.list.items.is_empty());
        // The drawing is opaque to us, but a formula that drew nothing would
        // be an empty drawing.
        let drawing = painter.finish();
        assert!(format!("{drawing:?}").len() > 4);
    }

    #[test]
    fn drawing_at_a_bigger_size_draws_more() {
        let layout = typeset(&MathExpression::new("\\frac{a}{b}"), MathDisplayMode::Block).unwrap();
        let small = format!("{:?}", draw(&layout, 10.0).finish());
        let large = format!("{:?}", draw(&layout, 40.0).finish());
        assert_ne!(small, large);
    }
}
