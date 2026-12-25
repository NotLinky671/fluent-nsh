//! Where every piece of a formula stands.
//!
//! The typesetter answers where ink goes; this module answers where the
//! structure goes: the rectangle of every slot, a caret stop at every position
//! the model allows, and which position a point means. Every number is read
//! from the layout box tree the display list was flattened from, placed by the
//! same rules the drawing was placed by, so a caret cannot drift from the ink.
//!
//! The walk pairs the structure with the boxes in the same order the layout
//! built them: a leaf takes one box per character it holds, a structure takes
//! the one box the typesetter made for it. Nothing here estimates a width
//! from a character count.

use ratex_layout::layout_box::{BoxContent, LayoutBox};

use crate::math::ast::MathNode;
use crate::math::error::MathError;
use crate::math::expression::{MathExpression, MathSyntax};
use crate::math::latex::ast_from_latex;
use crate::math::layout::MathLayout;

use super::position::{MathPosition, MathStep, is_leaf, item_units, slot_items};

/// How far an empty slot reaches above its baseline, in ems of its own size:
/// a slot with nothing in it still needs a line to stand the caret on.
pub const EMPTY_SLOT_ASCENT: f64 = 0.75;

/// How far an empty slot reaches below its baseline, in ems.
pub const EMPTY_SLOT_DESCENT: f64 = 0.25;

/// How far past its content a slot still takes a click, in ems.
pub const SLOT_HIT_PADDING: f64 = 0.15;

/// The narrowest a caret is drawn, in points, so a hairline is still a line.
pub const MIN_CARET_WIDTH: f64 = 1.0;

/// A rectangle in a formula, in points from the formula box top left, y
/// growing downward as the canvas does.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MathRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl MathRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The right edge.
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    /// The bottom edge.
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    /// The smallest rectangle holding both.
    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self {
            x,
            y,
            width: self.right().max(other.right()) - x,
            height: self.bottom().max(other.bottom()) - y,
        }
    }

    /// Whether the point is inside, edges included.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }

    /// Whether the rectangle has an area worth drawing.
    pub fn is_visible(&self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }
}

/// A place a caret can stand, with the line it stands on.
#[derive(Clone, Debug, PartialEq)]
pub struct MathCaretStop {
    /// The position this stop is the geometry of.
    pub position: MathPosition,
    /// The left edge of the caret, in points from the formula left.
    pub x: f64,
    /// How far the caret reaches above the formula baseline, in points.
    pub top: f64,
    /// How far it reaches below, in points.
    pub bottom: f64,
    /// The slot this stop belongs to, by index in [`MathGeometry::slots`].
    pub slot: usize,
    /// The font size of the piece the caret stands on, in points: a script
    /// caret is shorter than the one on the base, as the script is.
    pub size: f64,
}

impl MathCaretStop {
    /// The caret height, in points.
    pub fn height(&self) -> f64 {
        self.top + self.bottom
    }

    /// The caret as a rectangle, given where the formula baseline sits in
    /// the box, in points from its top.
    pub fn rect(&self, baseline: f64) -> MathRect {
        MathRect::new(
            self.x,
            baseline - self.top,
            MIN_CARET_WIDTH,
            self.height().max(MIN_CARET_WIDTH),
        )
    }
}

/// A slot of the structure: the space one position chain addresses, with the
/// rectangle it occupies and the stops inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct MathSlotGeometry {
    /// The steps from the formula root to this slot.
    pub steps: Vec<MathStep>,
    /// The left edge, in points from the formula left.
    pub x: f64,
    /// How wide the slot is: how far the caret travels inside it.
    pub width: f64,
    /// How far it reaches above the formula baseline, in points.
    pub top: f64,
    /// How far it reaches below the formula baseline, in points.
    pub bottom: f64,
    /// The font size of the slot, in points.
    pub size: f64,
    /// Whether the slot holds nothing yet.
    pub empty: bool,
    /// The first caret stop of this slot, by index in
    /// [`MathGeometry::stops`].
    pub first_stop: usize,
    /// How many stops the slot holds: one more than its units.
    pub stop_count: usize,
}

impl MathSlotGeometry {
    /// The slot as a rectangle, given where the formula baseline sits.
    pub fn rect(&self, baseline: f64) -> MathRect {
        MathRect::new(
            self.x,
            baseline - self.top,
            self.width,
            self.top + self.bottom,
        )
    }

    /// The rectangle a click on the slot is tested against: the slot's own
    /// box, widened by a little so a thin or empty slot still takes one, and
    /// never narrower than a caret.
    pub fn hit_rect(&self, baseline: f64) -> MathRect {
        let pad = SLOT_HIT_PADDING * self.size;
        let width = self.width.max(MIN_CARET_WIDTH * 2.0);
        MathRect::new(
            self.x - pad,
            baseline - self.top - pad,
            width + pad * 2.0,
            self.top + self.bottom + pad * 2.0,
        )
    }
}

/// Where a structure stands: its own box, for drawing a focus ring or a
/// selection around it.
#[derive(Clone, Debug, PartialEq)]
pub struct MathNodeBounds {
    /// The steps from the formula root to the structure.
    pub steps: Vec<MathStep>,
    /// The left edge, in points from the formula left.
    pub x: f64,
    /// How wide the structure draws.
    pub width: f64,
    /// How far it reaches above the formula baseline, in points.
    pub top: f64,
    /// How far below.
    pub bottom: f64,
    /// The font size it was set at, in points.
    pub size: f64,
}

impl MathNodeBounds {
    /// The structure as a rectangle, given where the formula baseline sits.
    pub fn rect(&self, baseline: f64) -> MathRect {
        MathRect::new(
            self.x,
            baseline - self.top,
            self.width,
            self.top + self.bottom,
        )
    }
}

/// Every place a caret can stand in one laid out formula, by font size.
#[derive(Clone, Debug, Default)]
pub struct MathGeometry {
    stops: Vec<MathCaretStop>,
    slots: Vec<MathSlotGeometry>,
    nodes: Vec<MathNodeBounds>,
    width: f64,
    height: f64,
    baseline: f64,
}

impl MathGeometry {
    /// The geometry of `expression` set at `size` points per em.
    pub fn of(expression: &MathExpression, size: f32) -> Result<Self, MathError> {
        let ast = expression_ast(expression)?;
        let layout = crate::math::cache::layout(expression)?;
        Ok(Self::build(&ast, &layout, size))
    }

    /// The geometry of `ast` laid out as `layout`, at `size` points per em.
    pub fn build(ast: &MathNode, layout: &MathLayout, size: f32) -> Self {
        let mut walk = Walk {
            size: size as f64,
            stops: Vec::new(),
            slots: Vec::new(),
            nodes: Vec::new(),
            steps: Vec::new(),
        };
        match layout.tree() {
            Some(root) => walk.slot(ast, root, 0.0, 0.0, 1.0, true),
            None => walk.empty_root(),
        }
        Self {
            stops: walk.stops,
            slots: walk.slots,
            nodes: walk.nodes,
            width: layout.width_at(size) as f64,
            height: layout.height_at(size) as f64,
            baseline: layout.baseline_at(size) as f64,
        }
    }

    /// How wide the formula draws, in points.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// How tall its box is, in points.
    pub fn height(&self) -> f64 {
        self.height
    }

    /// How far the formula baseline is below the box top, in points.
    pub fn baseline(&self) -> f64 {
        self.baseline
    }

    /// Every caret stop, in document order.
    pub fn stops(&self) -> &[MathCaretStop] {
        &self.stops
    }

    /// Every editable slot.
    pub fn slots(&self) -> &[MathSlotGeometry] {
        &self.slots
    }

    /// Where every structure stands.
    pub fn nodes(&self) -> &[MathNodeBounds] {
        &self.nodes
    }

    /// The stop at `position`, when the formula has one there.
    pub fn caret(&self, position: &MathPosition) -> Option<&MathCaretStop> {
        self.stops.iter().find(|stop| &stop.position == position)
    }

    /// The index of `position` in document order.
    pub fn index_of(&self, position: &MathPosition) -> Option<usize> {
        self.stops
            .iter()
            .position(|stop| &stop.position == position)
    }

    /// The stop at `index`.
    pub fn stop(&self, index: usize) -> Option<&MathCaretStop> {
        self.stops.get(index)
    }

    /// The index of the stop nearest to a point of the formula box, in
    /// points from its top left.
    ///
    /// The point is scored by how far it is from each caret line horizontally
    /// and vertically, so a click inside the denominator picks a denominator
    /// stop and a click beside the fraction picks the nearest edge.
    pub fn nearest(&self, x: f64, y: f64) -> Option<usize> {
        let up = self.baseline - y;
        let mut best: Option<(f64, usize)> = None;
        for (index, stop) in self.stops.iter().enumerate() {
            let dx = (x - stop.x).abs();
            let dy = if up <= stop.top && up >= -stop.bottom {
                0.0
            } else if up > stop.top {
                up - stop.top
            } else {
                -stop.bottom - up
            };
            let score = dx + dy * 3.0;
            if best.is_none_or(|(best_score, _)| score < best_score) {
                best = Some((score, index));
            }
        }
        best.map(|(_, index)| index)
    }

    /// The slot a position stands in.
    pub fn slot_of(&self, position: &MathPosition) -> Option<&MathSlotGeometry> {
        let index = self.caret(position)?.slot;
        self.slots.get(index)
    }

    /// The caret as a rectangle in the formula box, or nothing when the
    /// position is not in the formula.
    pub fn caret_rect(&self, position: &MathPosition) -> Option<MathRect> {
        self.caret(position).map(|stop| stop.rect(self.baseline))
    }

    /// The rectangle of the slot a position stands in.
    pub fn slot_rect(&self, position: &MathPosition) -> Option<MathRect> {
        self.slot_of(position).map(|slot| slot.rect(self.baseline))
    }

    /// The rectangles covering a selection between two positions.
    ///
    /// Each slot the selection crosses contributes one rectangle from its
    /// first covered stop to its last, so a selection through a numerator and
    /// a denominator covers both and the bar between them.
    pub fn selection_rects(&self, anchor: &MathPosition, head: &MathPosition) -> Vec<MathRect> {
        let (Some(from), Some(to)) = (self.index_of(anchor), self.index_of(head)) else {
            return Vec::new();
        };
        let (from, to) = if from <= to { (from, to) } else { (to, from) };
        let mut rects: Vec<MathRect> = Vec::new();
        for slot in &self.slots {
            let first = slot.first_stop.max(from);
            let last = (slot.first_stop + slot.stop_count.saturating_sub(1)).min(to);
            if first > last {
                continue;
            }
            let left = self.stops[first].x;
            let right = self.stops[last].x;
            if right - left < 0.01 {
                continue;
            }
            let rect = MathRect::new(
                left,
                self.baseline - slot.top,
                right - left,
                slot.top + slot.bottom,
            );
            match rects.last_mut() {
                Some(previous)
                    if (previous.y - rect.y).abs() < 0.01
                        && (previous.height - rect.height).abs() < 0.01
                        && (previous.right() - rect.x).abs() < 0.01 =>
                {
                    previous.width += rect.width;
                }
                _ => rects.push(rect),
            }
        }
        rects
    }
}

/// The structure a formula is edited as: the LaTeX the typesetter reads.
fn expression_ast(expression: &MathExpression) -> Result<MathNode, MathError> {
    match expression.math_syntax() {
        MathSyntax::Latex => ast_from_latex(expression.trimmed()),
        _ => ast_from_latex(expression.resolved()?.trimmed()),
    }
}

/// One box of a slot, with where it starts: a kern is spacing, not an item.
struct Entry<'a> {
    bx: &'a LayoutBox,
    x: f64,
    width: f64,
}

/// The child boxes of a slot box, left to right, with their points.
fn entries<'a>(bx: &'a LayoutBox, x: f64, scale: f64, size: f64) -> Vec<Entry<'a>> {
    let unit = scale * size;
    match &bx.content {
        BoxContent::HBox(children) => {
            let mut out = Vec::with_capacity(children.len());
            let mut cursor = x;
            for child in children {
                let width = child.width * unit;
                if !matches!(child.content, BoxContent::Kern | BoxContent::Empty) {
                    out.push(Entry {
                        bx: child,
                        x: cursor,
                        width,
                    });
                }
                cursor += width;
            }
            out
        }
        _ => vec![Entry {
            bx,
            x,
            width: bx.width * unit,
        }],
    }
}

/// One character box of a leaf, with its advance.
#[derive(Clone, Copy, Debug)]
struct GlyphBox {
    x: f64,
    width: f64,
}

/// The character boxes a leaf box draws, left to right: one per character for
/// a plain leaf, and the glyph positions of a shaped run for text.
fn glyph_boxes(bx: &LayoutBox, x: f64, scale: f64, size: f64, out: &mut Vec<GlyphBox>) {
    let unit = scale * size;
    match &bx.content {
        BoxContent::HBox(children) => {
            let mut cursor = x;
            for child in children {
                glyph_boxes(child, cursor, scale, size, out);
                cursor += child.width * unit;
            }
        }
        BoxContent::Glyph { .. } => out.push(GlyphBox {
            x,
            width: bx.width * unit,
        }),
        BoxContent::GlyphRun { glyphs } => {
            for (index, glyph) in glyphs.iter().enumerate() {
                let left = x + glyph.x * unit;
                let width = match glyphs.get(index + 1) {
                    Some(next) => (next.x - glyph.x) * unit,
                    None => bx.width * unit - glyph.x * unit,
                };
                out.push(GlyphBox { x: left, width });
            }
        }
        BoxContent::Kern | BoxContent::Empty => {}
        _ => out.push(GlyphBox {
            x,
            width: bx.width * unit,
        }),
    }
}

/// How a leaf's units are spread across the boxes that draw it.
struct LeafPlace {
    /// Where each unit boundary stands, one more than the units: the start of
    /// the leaf, then the start of every character after it.
    unit_x: Vec<f64>,
    right: f64,
}

/// The walk over the structure and its layout.
struct Walk {
    size: f64,
    stops: Vec<MathCaretStop>,
    slots: Vec<MathSlotGeometry>,
    nodes: Vec<MathNodeBounds>,
    steps: Vec<MathStep>,
}

impl Walk {
    fn empty_root(&mut self) {
        let ascent = EMPTY_SLOT_ASCENT * self.size;
        let descent = EMPTY_SLOT_DESCENT * self.size;
        self.slots.push(MathSlotGeometry {
            steps: Vec::new(),
            x: 0.0,
            width: 0.0,
            top: ascent,
            bottom: descent,
            size: self.size,
            empty: true,
            first_stop: 0,
            stop_count: 1,
        });
        self.stops.push(MathCaretStop {
            position: MathPosition::start(),
            x: 0.0,
            top: ascent,
            bottom: descent,
            slot: 0,
            size: self.size,
        });
    }

    /// One slot: the stops of every unit in it, then the slots of every
    /// structure in it.
    fn slot(&mut self, owner: &MathNode, bx: &LayoutBox, x: f64, y: f64, scale: f64, emit: bool) {
        let items = slot_items(owner);
        let in_row = matches!(owner, MathNode::Row(_));
        let mut boxes = entries(bx, x, scale, self.size);
        // The typesetter wraps a whole slot in one box when it is laid out on
        // its own, so a slot with several items may arrive as one box holding
        // the list: open it rather than losing every item inside.
        while items.len() > 1
            && boxes.len() == 1
            && matches!(boxes[0].bx.content, BoxContent::HBox(_))
        {
            let inner = boxes[0].bx;
            let inner_x = boxes[0].x;
            boxes = entries(inner, inner_x, scale, self.size);
        }
        let slot_size = self.size * scale;
        let height_pt = bx.height * scale * self.size;
        let depth_pt = bx.depth * scale * self.size;
        // A slot with nothing in it has a box of no extent, so it borrows the
        // line an empty slot still needs: one em of its own size, standing on
        // the slot's own baseline, pushed back below the formula baseline when
        // that would put part of the caret above the whole formula.
        let (above, below) = if height_pt <= f64::EPSILON && depth_pt <= f64::EPSILON {
            (
                EMPTY_SLOT_ASCENT * slot_size - y,
                EMPTY_SLOT_DESCENT * slot_size + y,
            )
        } else {
            (height_pt - y, depth_pt + y)
        };
        let empty = items.is_empty();
        let first_stop = self.stops.len();
        let slot_index = self.slots.len();
        if emit {
            self.slots.push(MathSlotGeometry {
                steps: self.steps.clone(),
                x,
                width: bx.width * scale * self.size,
                top: above,
                bottom: below,
                size: slot_size,
                empty,
                first_stop,
                stop_count: 0,
            });
        }
        let mut local: Vec<MathCaretStop> = Vec::new();
        let mut placed_items: Vec<(usize, f64, &LayoutBox)> = Vec::new();
        if items.is_empty() {
            local.push(MathCaretStop {
                position: MathPosition::new(self.steps.clone(), 0),
                x,
                top: above,
                bottom: below,
                slot: slot_index,
                size: slot_size,
            });
        } else {
            let one_to_one = boxes.len() == items.len();
            let mut cursor = 0usize;
            let mut unit_offset = 0usize;
            for (index, item) in items.iter().enumerate() {
                let units = item_units(item);
                let leaf = is_leaf(item);
                let start_x = boxes.get(cursor).map_or(x, |entry| entry.x);
                if leaf {
                    let mut glyphs: Vec<GlyphBox> = Vec::new();
                    let mut consumed = 0usize;
                    let mut right = start_x;
                    if one_to_one {
                        if let Some(entry) = boxes.get(cursor) {
                            glyph_boxes(entry.bx, entry.x, scale, self.size, &mut glyphs);
                            right = entry.x + entry.width;
                            consumed = 1;
                        }
                    } else {
                        let mut got = 0usize;
                        while got < units.max(1) && cursor + consumed < boxes.len() {
                            let entry = &boxes[cursor + consumed];
                            let before = glyphs.len();
                            glyph_boxes(entry.bx, entry.x, scale, self.size, &mut glyphs);
                            let added = glyphs.len() - before;
                            right = entry.x + entry.width;
                            consumed += 1;
                            got += added.max(1);
                        }
                    }
                    cursor += consumed;
                    let place = leaf_place(&glyphs, start_x, right, units);
                    for unit in 0..units {
                        local.push(MathCaretStop {
                            position: MathPosition::new(self.steps.clone(), unit_offset + unit),
                            x: place.unit_x.get(unit).copied().unwrap_or(place.right),
                            top: above,
                            bottom: below,
                            slot: slot_index,
                            size: slot_size,
                        });
                    }
                    unit_offset += units;
                } else {
                    local.push(MathCaretStop {
                        position: MathPosition::new(self.steps.clone(), unit_offset),
                        x: start_x,
                        top: above,
                        bottom: below,
                        slot: slot_index,
                        size: slot_size,
                    });
                    unit_offset += 1;
                    if let Some(entry) = boxes.get(cursor) {
                        placed_items.push((index, entry.x, entry.bx));
                        cursor += 1;
                    }
                }
            }
            if let Some(last) = local.last_mut() {
                let end_x = boxes.last().map(|entry| entry.x + entry.width).unwrap_or(x);
                if last.position.offset() < unit_offset {
                    let position = MathPosition::new(self.steps.clone(), unit_offset);
                    local.push(MathCaretStop {
                        position,
                        x: end_x,
                        top: above,
                        bottom: below,
                        slot: slot_index,
                        size: slot_size,
                    });
                } else {
                    last.x = end_x;
                }
            }
        }
        if emit {
            let count = local.len();
            self.stops.extend(local);
            if let Some(slot) = self.slots.get_mut(slot_index) {
                slot.stop_count = count;
            }
        }
        for (index, item_x, item_bx) in placed_items {
            if in_row {
                self.steps.push(MathStep::Child(index));
            }
            self.node(&items[index], item_bx, item_x, y, scale);
            if in_row {
                self.steps.pop();
            }
        }
    }

    /// One structure: its own bounds, then the slots it holds.
    fn node(&mut self, node: &MathNode, bx: &LayoutBox, x: f64, y: f64, scale: f64) {
        let unit = scale * self.size;
        match node {
            MathNode::Row(_) => {
                // A list nested in a list has no step of its own in the
                // position model, so only the boxes inside it are walked.
                self.slot(node, bx, x, y, scale, false);
            }
            MathNode::Fraction {
                numerator,
                denominator,
                ..
            } => {
                let Some(frac) = find(bx, |content| matches!(content, BoxContent::Fraction { .. }))
                else {
                    return;
                };
                let BoxContent::Fraction {
                    numer,
                    denom,
                    numer_shift,
                    denom_shift,
                    numer_scale,
                    denom_scale,
                    ..
                } = &frac.content
                else {
                    return;
                };
                self.bounds(frac, x, y, scale);
                let numer_x = x + (frac.width * unit - numer.width * unit * numer_scale) / 2.0;
                let numer_y = y - numer_shift * unit;
                self.steps.push(MathStep::Numerator);
                self.slot(
                    numerator,
                    numer,
                    numer_x,
                    numer_y,
                    scale * numer_scale,
                    true,
                );
                self.steps.pop();
                let denom_x = x + (frac.width * unit - denom.width * unit * denom_scale) / 2.0;
                let denom_y = y + denom_shift * unit;
                self.steps.push(MathStep::Denominator);
                self.slot(
                    denominator,
                    denom,
                    denom_x,
                    denom_y,
                    scale * denom_scale,
                    true,
                );
                self.steps.pop();
            }
            MathNode::Sqrt(body) => {
                let Some(radical) =
                    find(bx, |content| matches!(content, BoxContent::Radical { .. }))
                else {
                    return;
                };
                let BoxContent::Radical {
                    body: body_bx,
                    index,
                    index_offset,
                    index_scale,
                    rule_thickness,
                    ..
                } = &radical.content
                else {
                    return;
                };
                self.bounds(radical, x, y, scale);
                let radical_width = radical.width - index_offset - body_bx.width;
                let surd_x = x + index_offset * unit;
                if let Some(index_bx) = index {
                    let to_shift = 0.6 * (radical.height - radical.depth);
                    let index_x = surd_x + (5.0 / 18.0) * unit;
                    let index_y = y - to_shift * unit;
                    let _ = index_bx;
                    let _ = index_scale;
                    let _ = rule_thickness;
                    let _ = index_x;
                    let _ = index_y;
                }
                let body_x = surd_x + radical_width * unit;
                self.steps.push(MathStep::Radicand);
                self.slot(body, body_bx, body_x, y, scale, true);
                self.steps.pop();
            }
            MathNode::Root { index, body } => {
                let Some(radical) =
                    find(bx, |content| matches!(content, BoxContent::Radical { .. }))
                else {
                    return;
                };
                let BoxContent::Radical {
                    body: body_bx,
                    index: index_bx,
                    index_offset,
                    index_scale,
                    ..
                } = &radical.content
                else {
                    return;
                };
                self.bounds(radical, x, y, scale);
                let radical_width = radical.width - index_offset - body_bx.width;
                let surd_x = x + index_offset * unit;
                if let Some(index_bx) = index_bx {
                    let to_shift = 0.6 * (radical.height - radical.depth);
                    let index_x = surd_x + (5.0 / 18.0) * unit;
                    let index_y = y - to_shift * unit;
                    self.steps.push(MathStep::RootIndex);
                    self.slot(index, index_bx, index_x, index_y, scale * index_scale, true);
                    self.steps.pop();
                } else {
                    self.steps.push(MathStep::RootIndex);
                    self.slot(index, body_bx, surd_x, y, scale, true);
                    self.steps.pop();
                }
                let body_x = surd_x + radical_width * unit;
                self.steps.push(MathStep::Radicand);
                self.slot(body, body_bx, body_x, y, scale, true);
                self.steps.pop();
            }
            MathNode::Scripts {
                base,
                subscript,
                superscript,
            } => {
                if let Some(sup) = find(bx, |content| matches!(content, BoxContent::SupSub { .. }))
                {
                    let BoxContent::SupSub {
                        base: base_bx,
                        sup: sup_bx,
                        sub: sub_bx,
                        sup_shift,
                        sub_shift,
                        sup_scale,
                        sub_scale,
                        center_scripts,
                        italic_correction,
                        sub_h_kern,
                    } = &sup.content
                    else {
                        return;
                    };
                    self.bounds(sup, x, y, scale);
                    let base_x = if *center_scripts {
                        x + (sup.width - base_bx.width) * unit / 2.0
                    } else {
                        x
                    };
                    self.steps.push(MathStep::Base);
                    self.slot(base, base_bx, base_x, y, scale, true);
                    self.steps.pop();
                    if let (Some(script), Some(script_bx)) = (superscript, sup_bx) {
                        let child = scale * sup_scale;
                        let script_x = if *center_scripts {
                            x + (sup.width * unit - script_bx.width * child * self.size) / 2.0
                        } else {
                            base_x + (base_bx.width + italic_correction) * unit
                        };
                        self.steps.push(MathStep::Superscript);
                        self.slot(
                            script,
                            script_bx,
                            script_x,
                            y - sup_shift * unit,
                            child,
                            true,
                        );
                        self.steps.pop();
                    }
                    if let (Some(script), Some(script_bx)) = (subscript, sub_bx) {
                        let child = scale * sub_scale;
                        let script_x = if *center_scripts {
                            x + (sup.width * unit - script_bx.width * child * self.size) / 2.0
                        } else {
                            base_x + base_bx.width * unit + sub_h_kern * unit
                        };
                        self.steps.push(MathStep::Subscript);
                        self.slot(
                            script,
                            script_bx,
                            script_x,
                            y + sub_shift * unit,
                            child,
                            true,
                        );
                        self.steps.pop();
                    }
                    return;
                }
                if let Some(limits) =
                    find(bx, |content| matches!(content, BoxContent::OpLimits { .. }))
                {
                    let BoxContent::OpLimits {
                        base: base_bx,
                        sup: sup_bx,
                        sub: sub_bx,
                        base_shift,
                        sup_kern,
                        sub_kern,
                        slant,
                        sup_scale,
                        sub_scale,
                    } = &limits.content
                    else {
                        return;
                    };
                    self.bounds(limits, x, y, scale);
                    let base_x = x + (limits.width - base_bx.width) * unit / 2.0;
                    self.steps.push(MathStep::Base);
                    self.slot(base, base_bx, base_x, y + base_shift * unit, scale, true);
                    self.steps.pop();
                    if let (Some(script), Some(script_bx)) = (superscript, sup_bx) {
                        let child = scale * sup_scale;
                        let script_x = x
                            + (limits.width * unit - script_bx.width * child * self.size) / 2.0
                            + slant * unit / 2.0;
                        let script_y = y
                            - (base_bx.height - base_shift) * unit
                            - sup_kern * unit
                            - script_bx.depth * child * self.size;
                        self.steps.push(MathStep::Superscript);
                        self.slot(script, script_bx, script_x, script_y, child, true);
                        self.steps.pop();
                    }
                    if let (Some(script), Some(script_bx)) = (subscript, sub_bx) {
                        let child = scale * sub_scale;
                        let script_x = x
                            + (limits.width * unit - script_bx.width * child * self.size) / 2.0
                            - slant * unit / 2.0;
                        let script_y = y
                            + (base_bx.depth + base_shift) * unit
                            + sub_kern * unit
                            + script_bx.height * child * self.size;
                        self.steps.push(MathStep::Subscript);
                        self.slot(script, script_bx, script_x, script_y, child, true);
                        self.steps.pop();
                    }
                }
            }
            MathNode::UnderOver {
                base,
                under,
                over,
                accent_over,
                accent_under,
            } => {
                if let Some(limits) =
                    find(bx, |content| matches!(content, BoxContent::OpLimits { .. }))
                {
                    let BoxContent::OpLimits {
                        base: base_bx,
                        sup: sup_bx,
                        sub: sub_bx,
                        base_shift,
                        sup_kern,
                        sub_kern,
                        slant,
                        sup_scale,
                        sub_scale,
                    } = &limits.content
                    else {
                        return;
                    };
                    self.bounds(limits, x, y, scale);
                    let base_x = x + (limits.width - base_bx.width) * unit / 2.0;
                    self.steps.push(MathStep::Base);
                    self.slot(base, base_bx, base_x, y + base_shift * unit, scale, true);
                    self.steps.pop();
                    if let (Some(script), Some(script_bx)) = (over, sup_bx) {
                        let child = scale * sup_scale;
                        let script_x = x
                            + (limits.width * unit - script_bx.width * child * self.size) / 2.0
                            + slant * unit / 2.0;
                        let script_y = y
                            - (base_bx.height - base_shift) * unit
                            - sup_kern * unit
                            - script_bx.depth * child * self.size;
                        self.steps.push(MathStep::Over);
                        self.slot(script, script_bx, script_x, script_y, child, true);
                        self.steps.pop();
                    }
                    if let (Some(script), Some(script_bx)) = (under, sub_bx) {
                        let child = scale * sub_scale;
                        let script_x = x
                            + (limits.width * unit - script_bx.width * child * self.size) / 2.0
                            - slant * unit / 2.0;
                        let script_y = y
                            + (base_bx.depth + base_shift) * unit
                            + sub_kern * unit
                            + script_bx.height * child * self.size;
                        self.steps.push(MathStep::Under);
                        self.slot(script, script_bx, script_x, script_y, child, true);
                        self.steps.pop();
                    }
                    return;
                }
                if let Some(accent_box) =
                    find(bx, |content| matches!(content, BoxContent::Accent { .. }))
                {
                    let BoxContent::Accent {
                        base: base_bx,
                        accent: mark_bx,
                        clearance,
                        skew,
                        is_below,
                        under_gap_em,
                    } = &accent_box.content
                    else {
                        return;
                    };
                    self.bounds(accent_box, x, y, scale);
                    let _ = mark_bx;
                    let _ = skew;
                    self.steps.push(MathStep::Base);
                    self.slot(base, base_bx, x, y, scale, true);
                    self.steps.pop();
                    let child = if *is_below { under } else { over };
                    let use_step = if *is_below {
                        MathStep::Under
                    } else {
                        MathStep::Over
                    };
                    if let Some(script) = child {
                        let accent_x = x + (base_bx.width - mark_bx.width) * unit / 2.0;
                        let accent_y = if *is_below {
                            y + (base_bx.depth + under_gap_em) * unit + mark_bx.height * unit
                        } else {
                            y - clearance * unit
                                + (mark_bx.height - 0.35_f64.min(mark_bx.height)) * unit
                        };
                        self.steps.push(use_step);
                        self.slot(script, mark_bx, accent_x, accent_y, scale, true);
                        self.steps.pop();
                    }
                    return;
                }
                if let Some(overline) =
                    find(bx, |content| matches!(content, BoxContent::Overline { .. }))
                {
                    let BoxContent::Overline { body, .. } = &overline.content else {
                        return;
                    };
                    self.bounds(overline, x, y, scale);
                    self.steps.push(MathStep::Base);
                    self.slot(base, body, x, y, scale, true);
                    self.steps.pop();
                    let _ = accent_over;
                }
                if let Some(underline) = find(bx, |content| {
                    matches!(content, BoxContent::Underline { .. })
                }) {
                    let BoxContent::Underline { body, .. } = &underline.content else {
                        return;
                    };
                    self.bounds(underline, x, y, scale);
                    self.steps.push(MathStep::Base);
                    self.slot(base, body, x, y, scale, true);
                    self.steps.pop();
                    let _ = accent_under;
                }
            }
            MathNode::Accent { base, under, .. } => {
                let Some(accent_box) =
                    find(bx, |content| matches!(content, BoxContent::Accent { .. }))
                else {
                    return;
                };
                let BoxContent::Accent { base: base_bx, .. } = &accent_box.content else {
                    return;
                };
                self.bounds(accent_box, x, y, scale);
                self.steps.push(MathStep::Base);
                self.slot(base, base_bx, x, y, scale, true);
                self.steps.pop();
                let _ = under;
            }
            MathNode::Delimited { body, .. } | MathNode::Style { body, .. } => {
                if let Some(left_right) = find(bx, |content| {
                    matches!(content, BoxContent::LeftRight { .. })
                }) {
                    let BoxContent::LeftRight { left, inner, .. } = &left_right.content else {
                        return;
                    };
                    self.bounds(left_right, x, y, scale);
                    let inner_x = x + left.width * unit;
                    self.steps.push(MathStep::Child(0));
                    self.slot(body, inner, inner_x, y, scale, true);
                    self.steps.pop();
                    return;
                }
                self.steps.push(MathStep::Child(0));
                self.slot(body, bx, x, y, scale, true);
                self.steps.pop();
            }
            MathNode::Matrix { rows, .. } => {
                // A fenced matrix is laid out as a LeftRight whose inner box is
                // the Array. Its grid starts after the opening delimiter, not at
                // the left edge of the matrix node.
                let Some((array_box, array_offset)) = find_placed(bx, 0.0, |content| {
                    matches!(content, BoxContent::Array { .. })
                }) else {
                    return;
                };
                let array_x = x + array_offset * unit;
                let BoxContent::Array {
                    cells,
                    col_widths,
                    col_aligns,
                    row_heights,
                    row_depths,
                    col_gaps,
                    offset,
                    content_x_offset,
                    ..
                } = &array_box.content
                else {
                    return;
                };
                // The node's own box includes its fences; the grid alone would
                // be narrower and would put a focus ring inside the parentheses.
                self.bounds(bx, x, y, scale);
                let mut cursor_y = y - offset * unit;
                for (row, cells_row) in cells.iter().enumerate() {
                    let height = row_heights.get(row).copied().unwrap_or(0.0);
                    cursor_y += height * unit;
                    let mut cursor_x = array_x + content_x_offset * unit;
                    for (column, cell) in cells_row.iter().enumerate() {
                        let width = col_widths.get(column).copied().unwrap_or(0.0);
                        let align = col_aligns.get(column).copied().unwrap_or(b'c');
                        let cell_x = match align {
                            b'l' => cursor_x,
                            b'r' => cursor_x + (width - cell.width) * unit,
                            _ => cursor_x + (width - cell.width) * unit / 2.0,
                        };
                        if let Some(ast_row) = rows.get(row)
                            && let Some(cell_ast) = ast_row.get(column)
                        {
                            self.steps.push(MathStep::Cell { row, column });
                            self.slot(cell_ast, cell, cell_x, cursor_y, scale, true);
                            self.steps.pop();
                        }
                        cursor_x += width * unit;
                        if column + 1 < cells_row.len() {
                            cursor_x += col_gaps.get(column).copied().unwrap_or(0.0) * unit;
                        }
                    }
                    cursor_y += row_depths.get(row).copied().unwrap_or(0.0) * unit;
                }
            }
            _ => {}
        }
    }

    /// Records where a structure stands.
    fn bounds(&mut self, bx: &LayoutBox, x: f64, y: f64, scale: f64) {
        let unit = scale * self.size;
        self.nodes.push(MathNodeBounds {
            steps: self.steps.clone(),
            x,
            width: bx.width * unit,
            top: bx.height * unit - y,
            bottom: bx.depth * unit + y,
            size: self.size * scale,
        });
    }
}

/// Where the units of a leaf stand, one boundary per unit and the start.
fn leaf_place(glyphs: &[GlyphBox], start: f64, right: f64, units: usize) -> LeafPlace {
    let mut unit_x = Vec::with_capacity(units + 1);
    unit_x.push(start);
    for unit in 1..=units {
        let x = match glyphs.get(unit) {
            Some(glyph) => glyph.x,
            None => match glyphs.last() {
                Some(last) => (last.x + last.width).min(right.max(last.x)),
                None => right,
            },
        };
        unit_x.push(x);
    }
    LeafPlace { unit_x, right }
}

/// Like [`find`], and also reports where the match starts on the x axis, in
/// ems from the left of `bx`. An HBox advances by the widths of its children;
/// a LeftRight puts its inner box after its opening delimiter.
fn find_placed(
    bx: &LayoutBox,
    x: f64,
    want: impl Fn(&BoxContent) -> bool + Copy,
) -> Option<(&LayoutBox, f64)> {
    if want(&bx.content) {
        return Some((bx, x));
    }
    match &bx.content {
        BoxContent::HBox(children) => {
            let mut left = x;
            for child in children {
                if let Some(found) = find_placed(child, left, want) {
                    return Some(found);
                }
                left += child.width;
            }
            None
        }
        BoxContent::LeftRight { left, inner, .. } => find_placed(inner, x + left.width, want),
        BoxContent::RaiseBox { body, .. }
        | BoxContent::Scaled { body, .. }
        | BoxContent::Framed { body, .. }
        | BoxContent::Angl { body, .. }
        | BoxContent::Overline { body, .. }
        | BoxContent::Underline { body, .. } => find_placed(body, x, want),
        _ => None,
    }
}

/// The first box in `bx` whose content matches, looking inside the wrappers
/// the typesetter adds around a single construct.
fn find(bx: &LayoutBox, want: impl Fn(&BoxContent) -> bool + Copy) -> Option<&LayoutBox> {
    if want(&bx.content) {
        return Some(bx);
    }
    match &bx.content {
        BoxContent::HBox(children) => {
            for child in children {
                if let Some(found) = find(child, want) {
                    return Some(found);
                }
            }
            None
        }
        BoxContent::RaiseBox { body, .. }
        | BoxContent::Scaled { body, .. }
        | BoxContent::Framed { body, .. }
        | BoxContent::Angl { body, .. }
        | BoxContent::Overline { body, .. }
        | BoxContent::Underline { body, .. }
        | BoxContent::LeftRight { inner: body, .. } => find(body, want),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::editor::position::caret_positions;
    use crate::math::expression::MathDisplayMode;
    use crate::math::latex::ast_from_latex;

    fn geometry(source: &'static str) -> MathGeometry {
        let expression = MathExpression::new(source);
        MathGeometry::of(&expression, 16.0).expect("the formula lays out")
    }

    fn ast(source: &str) -> MathNode {
        ast_from_latex(source).expect("the formula parses")
    }

    /// The stops whose chain ends in `steps`: the root may collapse a list of
    /// one item, so a chain is matched by where it ends rather than from the
    /// top.
    fn stops_in<'a>(geometry: &'a MathGeometry, steps: &[MathStep]) -> Vec<&'a MathCaretStop> {
        geometry
            .stops()
            .iter()
            .filter(|stop| {
                let chain = stop.position.steps();
                chain.len() >= steps.len() && chain[chain.len() - steps.len()..] == *steps
            })
            .collect()
    }

    #[test]
    fn every_position_of_a_simple_row_has_a_stop() {
        let geometry = geometry("a+b");
        let expected = caret_positions(&ast("a+b"));
        for position in &expected {
            assert!(
                geometry.caret(position).is_some(),
                "the position {position} has no stop"
            );
        }
        assert!(expected.len() > 3);
    }

    #[test]
    fn a_caret_travels_left_to_right_across_the_row() {
        let geometry = geometry("a+b");
        let row: Vec<f64> = stops_in(&geometry, &[]).iter().map(|stop| stop.x).collect();
        assert!(row.len() >= 4, "the row has {row:?}");
        for pair in row.windows(2) {
            assert!(pair[1] >= pair[0], "the caret went backwards: {row:?}");
            assert!(pair[1] - pair[0] > 1.0, "the caret did not move: {row:?}");
        }
    }

    #[test]
    fn the_numerator_stands_above_the_denominator() {
        let geometry = geometry("\\frac{a+b}{c+d}");
        let numerator = stops_in(&geometry, &[MathStep::Numerator]);
        let denominator = stops_in(&geometry, &[MathStep::Denominator]);
        assert_eq!(
            numerator.len(),
            4,
            "one stop per unit plus the end of the slot"
        );
        assert_eq!(denominator.len(), 4);
        let top = numerator[0];
        let bottom = denominator[0];
        assert!(top.top > 0.0, "the numerator reaches above its baseline");
        assert!(
            bottom.top < top.top,
            "the denominator caret ({}) is not below the numerator one ({})",
            bottom.top,
            top.top
        );
        assert!(top.size > 0.0 && bottom.size > 0.0);
    }

    #[test]
    fn the_caret_of_a_script_is_shorter_than_the_base_ones() {
        let geometry = geometry("x_i^2");
        let base = stops_in(&geometry, &[MathStep::Base]);
        let superscript = stops_in(&geometry, &[MathStep::Superscript]);
        let subscript = stops_in(&geometry, &[MathStep::Subscript]);
        assert!(!base.is_empty() && !superscript.is_empty() && !subscript.is_empty());
        // The script caret is set at the script own size, and it stands
        // above the base line rather than on it.
        assert!(superscript[0].size < base[0].size);
        assert!(subscript[0].size < base[0].size);
        assert!(superscript[0].bottom < 0.0);
        assert!(subscript[0].top < base[0].top);
    }

    #[test]
    fn a_click_inside_the_denominator_lands_in_it() {
        let geometry = geometry("\\frac{a+b}{c+d}");
        let denominator = stops_in(&geometry, &[MathStep::Denominator]);
        let target = denominator[denominator.len() - 1];
        let line = geometry.baseline() - target.top;
        let index = geometry.nearest(target.x, line).expect("a stop is nearest");
        let stop = geometry.stop(index).expect("the stop exists");
        assert_eq!(stop.position.steps(), &[MathStep::Denominator]);
    }

    #[test]
    fn an_empty_fraction_still_has_a_caret_in_both_slots() {
        let geometry = geometry("\\frac{}{}");
        let numerator = stops_in(&geometry, &[MathStep::Numerator]);
        let denominator = stops_in(&geometry, &[MathStep::Denominator]);
        assert_eq!(numerator.len(), 1);
        assert_eq!(denominator.len(), 1);
        assert!(numerator[0].height() > 0.0);
        assert!(
            geometry
                .caret_rect(&MathPosition::new(vec![MathStep::Numerator], 0))
                .is_some()
        );
    }

    #[test]
    fn a_matrix_cell_has_its_own_caret() {
        let geometry = geometry("\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}");
        for row in 0..2 {
            for column in 0..2 {
                let steps = [MathStep::Cell { row, column }];
                let stops = stops_in(&geometry, &steps);
                assert!(!stops.is_empty(), "cell {row},{column} has no caret");
            }
        }
        let left = stops_in(&geometry, &[MathStep::Cell { row: 0, column: 0 }]);
        let right = stops_in(&geometry, &[MathStep::Cell { row: 0, column: 1 }]);
        assert!(
            right[0].x > left[0].x,
            "the second column is not to the right"
        );
        // The fenced matrix is a LeftRight around an Array. The first cell
        // starts after the opening parenthesis, not at the node's left edge.
        assert!(
            left[0].x > geometry.width() * 0.15,
            "the first cell overlaps the opening fence"
        );
        let cell = geometry
            .slots()
            .iter()
            .find(|slot| slot.steps == [MathStep::Cell { row: 0, column: 0 }])
            .expect("the first cell has a slot");
        assert!(
            cell.x > geometry.width() * 0.15,
            "the cell rectangle overlaps the opening fence"
        );
        let rect = cell.hit_rect(geometry.baseline());
        let hit = crate::math::editor::hit(
            &geometry,
            rect.x + rect.width / 2.0,
            rect.y + rect.height / 2.0,
        )
        .expect("the cell takes a press");
        assert_eq!(hit.steps(), &[MathStep::Cell { row: 0, column: 0 }]);
    }

    #[test]
    fn a_selection_over_the_numerator_has_a_rectangle() {
        let geometry = geometry("\\frac{a+b}{c+d}");
        let anchor = MathPosition::new(vec![MathStep::Numerator], 0);
        let head = MathPosition::new(vec![MathStep::Numerator], 3);
        let rects = geometry.selection_rects(&anchor, &head);
        assert_eq!(rects.len(), 1, "one line of selection");
        assert!(rects[0].width > 0.0 && rects[0].height > 0.0);
        assert!(rects[0].y + rects[0].height < geometry.baseline());
    }

    #[test]
    fn geometry_is_finite_for_every_sample_structure() {
        for source in [
            "a",
            "12",
            "x_i^2",
            "\\sqrt{x^2+y^2}",
            "\\sqrt[3]{x}",
            "\\frac{a+b}{c+d}",
            "\\sum_{i=1}^{n} i",
            "\\int_0^1 x\\,dx",
            "\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}",
            "\\begin{pmatrix}a&b&c\\\\d&e&f\\end{pmatrix}",
            "\\text{if }x>0",
        ] {
            let geometry = geometry(source);
            for stop in geometry.stops() {
                assert!(stop.x.is_finite(), "{source}: a caret x is not finite");
                assert!(
                    stop.top.is_finite() && stop.bottom.is_finite(),
                    "{source}: a band is not finite"
                );
                assert!(
                    stop.top + stop.bottom > 0.0,
                    "{source}: a caret has no height"
                );
            }
            for slot in geometry.slots() {
                assert!(
                    slot.width.is_finite() && slot.x.is_finite(),
                    "{source}: a slot is not finite"
                );
            }
            assert!(
                geometry.width() > 0.0 && geometry.height() > 0.0,
                "{source}: the box is empty"
            );
        }
    }

    #[test]
    fn the_block_mode_keeps_the_same_stops() {
        let inline = MathExpression::new("\\frac{a}{b}");
        let block = inline.clone().display_mode(MathDisplayMode::Block);
        let inline_geometry = MathGeometry::of(&inline, 16.0).expect("inline lays out");
        let block_geometry = MathGeometry::of(&block, 16.0).expect("block lays out");
        assert!(block_geometry.height() > inline_geometry.height());
        assert_eq!(
            inline_geometry.stops().len(),
            block_geometry.stops().len(),
            "the same structure has a different number of carets"
        );
    }
}
