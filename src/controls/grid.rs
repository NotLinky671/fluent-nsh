//! WinUI's `Grid`: row and column layout through `RowDefinitions`,
//! `ColumnDefinitions`, `RowSpacing`, `ColumnSpacing`, the attached
//! `Grid.Row` / `Grid.Column` / `Grid.RowSpan` / `Grid.ColumnSpan`
//! properties, and the panel's `Padding`, `BorderBrush`, `BorderThickness`,
//! `CornerRadius` and `Background`.
//!
//! `Grid` is a `Panel`, not a `Control`: plain WinUI `Grid` has no template,
//! visual states, focus handling or animation of its own. This module builds
//! the same panel over NSH's CSS grid layout: [`GridLength`] definitions
//! become `grid-template-rows` / `grid-template-columns` tracks, and every
//! child is given explicit grid lines so NSH never auto-places or splits a
//! child across cells.
//!
//! ```ignore
//! use fluent_nsh::controls::{GridLength, GridSettings, fluent_grid};
//!
//! let panel = fluent_grid(
//!     GridSettings::new()
//!         .column_definitions([GridLength::auto(), GridLength::star(1.0)])
//!         .row_definitions([GridLength::auto()])
//!         .column_spacing(8.0_f32),
//!     |grid| {
//!         grid.child_at(0, 0, label)
//!             .child_at(0, 1, editor)
//!     },
//! );
//! ```

use nsh_core::element::{AnyElement, Element, Styled};
use nsh_core::prelude::*;

/// The maximum magnitude WinUI documents for `UIElement.ZIndex`.
const Z_INDEX_LIMIT: i32 = 1_000_000;

/// The largest track count NSH's `i16` grid lines can address: a cell ends
/// at line `count + 1`, which must fit in an `i16`.
const MAX_TRACKS: usize = i16::MAX as usize - 1;

/// One row or column definition of a [`fluent_grid`].
///
/// Matches WinUI's `GridLength`: a pixel length, an `Auto` content-sized
/// track, or a `Star` track sharing the remaining space by weight. A bare
/// `RowDefinition` / `ColumnDefinition` defaults to `1*`, which is also this
/// type's [`Default`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridLength {
    /// `GridUnitType.Auto`: sized to its content's desired size.
    Auto,
    /// `GridUnitType.Star`: shares remaining space in proportion to its
    /// weight. `Star(0.0)` takes no share.
    Star(f32),
    /// `GridUnitType.Pixel`: a fixed length in DIPs.
    Pixel(f32),
}

impl Default for GridLength {
    /// WinUI's `RowDefinition.Height` / `ColumnDefinition.Width` default:
    /// `1*` (one star).
    fn default() -> Self {
        Self::Star(1.0)
    }
}

impl GridLength {
    /// `GridLength.Auto`.
    pub const fn auto() -> Self {
        Self::Auto
    }

    /// A star definition with the given weight (`GridLength(value, Star)`).
    pub const fn star(weight: f32) -> Self {
        Self::Star(weight)
    }

    /// A fixed pixel definition (`GridLength(value)`).
    pub const fn pixel(value: f32) -> Self {
        Self::Pixel(value)
    }
}

/// Appearance and layout settings of a [`fluent_grid`].
///
/// Definitions are plain values: changing them means rebuilding the element.
/// Spacing, padding, borders, corners and background are reactive and follow
/// signals, memos and appearance changes.
#[derive(Clone, Debug)]
pub struct GridSettings {
    /// `RowDefinitions`, top to bottom. Empty, like an omitted or empty
    /// collection, means one effective `1*` row.
    pub row_definitions: Vec<GridLength>,
    /// `ColumnDefinitions`, left to right (right to left in RTL layout).
    /// Empty, like an omitted or empty collection, means one effective `1*`
    /// column.
    pub column_definitions: Vec<GridLength>,
    /// `RowSpacing` in DIPs (default `0`), added between adjacent rows.
    /// Reactive.
    pub row_spacing: Prop<f32>,
    /// `ColumnSpacing` in DIPs (default `0`), added between adjacent
    /// columns. Reactive.
    pub column_spacing: Prop<f32>,
    /// `Padding` in DIPs (default `0`). Reactive.
    pub padding: Prop<Edges<f32>>,
    /// `BorderBrush`; `None` paints no border, like WinUI's null default,
    /// while `BorderThickness` still reserves layout space. Reactive.
    pub border_brush: Option<Prop<AdaptiveColor>>,
    /// `BorderThickness` in DIPs (default `0`). Reactive.
    pub border_thickness: Prop<Edges<f32>>,
    /// `CornerRadius` in DIPs, per corner (default `0`). Reactive.
    pub corner_radius: Prop<Corners<f32>>,
    /// `Panel.Background`; `None` paints nothing, like the null default.
    /// Reactive.
    pub background: Option<Prop<AdaptiveColor>>,
}

impl Default for GridSettings {
    fn default() -> Self {
        Self {
            row_definitions: Vec::new(),
            column_definitions: Vec::new(),
            row_spacing: Prop::from(0.0_f32),
            column_spacing: Prop::from(0.0_f32),
            padding: Prop::from(Edges::all(0.0_f32)),
            border_brush: None,
            border_thickness: Prop::from(Edges::all(0.0_f32)),
            corner_radius: Prop::from(Corners::all(0.0_f32)),
            background: None,
        }
    }
}

impl GridSettings {
    /// The default settings: no definitions, no spacing, padding, border,
    /// corner radius or background.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `RowDefinitions`.
    pub fn row_definitions(mut self, definitions: impl IntoIterator<Item = GridLength>) -> Self {
        self.row_definitions = definitions.into_iter().collect();
        self
    }

    /// Sets `ColumnDefinitions`.
    pub fn column_definitions(mut self, definitions: impl IntoIterator<Item = GridLength>) -> Self {
        self.column_definitions = definitions.into_iter().collect();
        self
    }

    /// Sets `RowSpacing` in DIPs. Reactive.
    pub fn row_spacing(mut self, spacing: impl Into<Prop<f32>>) -> Self {
        self.row_spacing = spacing.into();
        self
    }

    /// Sets `ColumnSpacing` in DIPs. Reactive.
    pub fn column_spacing(mut self, spacing: impl Into<Prop<f32>>) -> Self {
        self.column_spacing = spacing.into();
        self
    }

    /// Sets `Padding`, one value per edge. Reactive.
    pub fn padding(mut self, padding: impl Into<Prop<Edges<f32>>>) -> Self {
        self.padding = padding.into();
        self
    }

    /// Sets `Padding` on every edge in DIPs. Reactive.
    pub fn padding_all(self, padding: f32) -> Self {
        self.padding(Edges::all(padding))
    }

    /// Sets `BorderBrush`. Reactive.
    pub fn border_brush(mut self, brush: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.border_brush = Some(brush.into());
        self
    }

    /// Sets `BorderThickness`, one value per edge. Reactive.
    pub fn border_thickness(mut self, thickness: impl Into<Prop<Edges<f32>>>) -> Self {
        self.border_thickness = thickness.into();
        self
    }

    /// Sets `BorderThickness` on every edge in DIPs. Reactive.
    pub fn border_thickness_all(self, thickness: f32) -> Self {
        self.border_thickness(Edges::all(thickness))
    }

    /// Sets `CornerRadius`, one value per corner. Reactive.
    pub fn corner_radius(mut self, radius: impl Into<Prop<Corners<f32>>>) -> Self {
        self.corner_radius = radius.into();
        self
    }

    /// Sets `CornerRadius` on every corner in DIPs. Reactive.
    pub fn corner_radius_all(self, radius: f32) -> Self {
        self.corner_radius(Corners::all(radius))
    }

    /// Sets `Background`. Reactive.
    pub fn background(mut self, color: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.background = Some(color.into());
        self
    }
}

/// The child list of a [`fluent_grid`], placed with the attached
/// `Grid.Row`, `Grid.Column`, `Grid.RowSpan`, `Grid.ColumnSpan` and
/// `UIElement.ZIndex` properties.
///
/// Row and column indices are zero-based like WinUI's attached properties;
/// the default cell is `(0, 0)`. Out-of-range indices clamp to the last
/// effective row/column, spans clamp to the available tracks, and negative
/// indices are treated as `0`. All placement values are reactive. Children
/// keep declaration order for equal `ZIndex` values; higher `ZIndex` values
/// draw and hit-test above lower ones.
#[derive(Default)]
pub struct GridBuilder {
    children: Vec<AnyElement>,
    row_count: usize,
    column_count: usize,
}

impl GridBuilder {
    /// An empty child list for the implicit one-cell grid (one `1*` row and
    /// column). [`fluent_grid`] supplies the effective track counts from its
    /// settings.
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            row_count: 1,
            column_count: 1,
        }
    }

    fn with_track_counts(row_count: usize, column_count: usize) -> Self {
        Self {
            children: Vec::new(),
            row_count,
            column_count,
        }
    }

    /// Adds a child at row `0`, column `0` with spans `1 × 1` and `ZIndex` 0.
    pub fn child<E>(self, child: E) -> Self
    where
        E: Element + Styled,
    {
        self.child_with_z(0_i32, 0_i32, 1_i32, 1_i32, 0_i32, child)
    }

    /// Adds a child at `row` and `column` with spans `1 × 1` and `ZIndex` 0.
    ///
    /// `row` and `column` are reactive, zero-based indices.
    pub fn child_at<E>(
        self,
        row: impl Into<Prop<i32>>,
        column: impl Into<Prop<i32>>,
        child: E,
    ) -> Self
    where
        E: Element + Styled,
    {
        self.child_with_z(row, column, 1_i32, 1_i32, 0_i32, child)
    }

    /// Adds a child at `row` and `column` spanning `row_span` rows and
    /// `column_span` columns, with `ZIndex` 0.
    ///
    /// All four values are reactive. Spans are clamped to at least `1` and
    /// to the tracks left from the start cell.
    pub fn child_spanning<E>(
        self,
        row: impl Into<Prop<i32>>,
        column: impl Into<Prop<i32>>,
        row_span: impl Into<Prop<i32>>,
        column_span: impl Into<Prop<i32>>,
        child: E,
    ) -> Self
    where
        E: Element + Styled,
    {
        self.child_with_z(row, column, row_span, column_span, 0_i32, child)
    }

    /// Adds a child at `row` and `column` spanning `row_span` rows and
    /// `column_span` columns, with `ZIndex`.
    ///
    /// Every placement value is reactive. `ZIndex` is clamped to WinUI's
    /// documented `±1,000,000` range.
    pub fn child_with_z<E>(
        mut self,
        row: impl Into<Prop<i32>>,
        column: impl Into<Prop<i32>>,
        row_span: impl Into<Prop<i32>>,
        column_span: impl Into<Prop<i32>>,
        z_index: impl Into<Prop<i32>>,
        child: E,
    ) -> Self
    where
        E: Element + Styled,
    {
        let row = row.into();
        let column = column.into();
        let row_span = row_span.into();
        let column_span = column_span.into();
        let z_index = z_index.into();

        let row_count = self.row_count;
        let column_count = self.column_count;

        // Each child gets its own single-cell wrapper. The wrapper is the
        // actual grid item (taking the placement and ZIndex) and clips the
        // child to the cell bounds, matching WinUI's layout clip when a child
        // is larger than its arranged cell.
        let placed = view()
            .grid()
            .grid_template_columns("1fr")
            .grid_template_rows("1fr")
            .overflow_hidden()
            .col_start(move || start_line(column.get(), column_count))
            .col_end(move || end_line(column.get(), column_span.get(), column_count))
            .row_start(move || start_line(row.get(), row_count))
            .row_end(move || end_line(row.get(), row_span.get(), row_count))
            .z_index(move || clamp_z_index(z_index.get()))
            .child(child);
        self.children.push(placed.into_element());
        self
    }
}

/// WinUI's `Grid`: a panel that lays out children in rows and columns.
///
/// `children` adds them in declaration order through a [`GridBuilder`].
/// `Grid` has no focus, keyboard handling, template or animation of its
/// own: interactive children keep their own behaviour, hit testing and
/// accessibility.
///
/// Definitions are converted to CSS grid tracks: [`GridLength::Pixel`] to
/// `<value>px`, [`GridLength::Star`] to `<weight>fr`, and
/// [`GridLength::Auto`] to `max-content`, which sizes to the cell content
/// like WinUI's `Auto`. When both definition collections are empty, the grid
/// behaves like WinUI's no-definitions shortcut: every child is measured
/// against the inner available size and overlaps in one cell. Positive star
/// weights are normalized against their sum so `0.25*` + `0.25*` fills the
/// grid like WinUI rather than taking only half as CSS `fr` would; `0*` stays
/// `0fr`. Every child is wrapped in a single-cell clipping container, so
/// content larger than its cell is clipped to the cell and content larger
/// than the grid is clipped to the grid bounds.
pub fn fluent_grid(
    settings: GridSettings,
    children: impl FnOnce(GridBuilder) -> GridBuilder,
) -> impl Styled + Accessible {
    let GridSettings {
        row_definitions,
        column_definitions,
        row_spacing,
        column_spacing,
        padding,
        border_brush,
        border_thickness,
        corner_radius,
        background,
    } = settings;

    let row_count = effective_track_count(&row_definitions);
    let column_count = effective_track_count(&column_definitions);
    let mut builder = children(GridBuilder::with_track_counts(row_count, column_count));

    // NSH computes grid intrinsic sizes from grid items, so a grid with no
    // children would otherwise report 0 × 0 even when fixed tracks and
    // spacing request space. WinUI reports the fixed defs plus spacing. A
    // hidden 0 × 0 item in the first cell makes NSH build every track without
    // adding content or visuals.
    if builder.children.is_empty()
        && (!row_definitions.is_empty() || !column_definitions.is_empty())
    {
        let filler = view()
            .w(px(0.0))
            .h(px(0.0))
            .invisible()
            .col_start(1_i16)
            .col_end(2_i16)
            .row_start(1_i16)
            .row_end(2_i16);
        builder.children.push(filler.into_element());
    }

    let mut grid = view()
        .grid()
        // WinUI layout-clips a Grid to its layout slot when fixed tracks,
        // spacing or child content make its desired size exceed the arranged
        // size. CSS grid paints overflowing items by default, so clip to the
        // grid bounds explicitly.
        .overflow_hidden()
        .grid_template_columns(axis_template(&column_definitions))
        .grid_template_rows(axis_template(&row_definitions))
        .gap_x(move || px(non_negative(column_spacing.get())))
        .gap_y(move || px(non_negative(row_spacing.get())))
        .pt(move || px(non_negative(padding.get().top)))
        .pr(move || px(non_negative(padding.get().right)))
        .pb(move || px(non_negative(padding.get().bottom)))
        .pl(move || px(non_negative(padding.get().left)))
        .border_t(move || px(non_negative(border_thickness.get().top)))
        .border_r(move || px(non_negative(border_thickness.get().right)))
        .border_b(move || px(non_negative(border_thickness.get().bottom)))
        .border_l(move || px(non_negative(border_thickness.get().left)))
        .rounded_tl(move || px(non_negative(corner_radius.get().top_left)))
        .rounded_tr(move || px(non_negative(corner_radius.get().top_right)))
        .rounded_br(move || px(non_negative(corner_radius.get().bottom_right)))
        .rounded_bl(move || px(non_negative(corner_radius.get().bottom_left)));
    if let Some(brush) = border_brush {
        grid = grid.border_color(move || brush.get());
    } else {
        // WinUI paints nothing for a null BorderBrush; NSH's default border
        // colour is opaque, so reserve border widths with a clear brush.
        grid = grid.border_color(AdaptiveColor::TRANSPARENT);
    }
    if let Some(background) = background {
        grid = grid.bg(move || background.get());
    }
    grid.children(builder.children)
}

/// Finite non-negative lengths; invalid or negative values rest at `0`.
fn non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// `ZIndex` restricted to WinUI's documented range.
fn clamp_z_index(value: i32) -> i32 {
    value.clamp(-Z_INDEX_LIMIT, Z_INDEX_LIMIT)
}

/// Effective track count for one axis: an empty definition list means one
/// `1*` track, and counts stop at NSH's addressable line limit.
fn effective_track_count(definitions: &[GridLength]) -> usize {
    definitions.len().clamp(1, MAX_TRACKS)
}

/// CSS track list for one axis. Pixel definitions keep their DIP value,
/// star definitions their relative weight, and `Auto` uses `max-content`,
/// which sizes the track to its content the way WinUI's `Auto` does. An empty
/// list becomes the implicit single `1*` track.
///
/// CSS `fr` tracks only consume a fraction of the free space when the flex
/// sum is below `1` (`0.25fr 0.25fr` takes half the width), whereas WinUI
/// always distributes all remaining space in proportion to the star weights
/// (`0.25* 0.25*` each take half). Normalize positive star weights to a unit
/// sum while leaving `0*` as `0fr` so zero-weight tracks still take no share.
fn axis_template(definitions: &[GridLength]) -> String {
    match definitions {
        [] => "1fr".to_owned(),
        definitions => {
            let definitions = &definitions[..definitions.len().min(MAX_TRACKS)];
            let max_weight = definitions
                .iter()
                .filter_map(|definition| match *definition {
                    GridLength::Star(weight) => Some(non_negative(weight)),
                    _ => None,
                })
                .fold(0.0_f32, f32::max);
            let scaled_weight = |weight: f32| weight / max_weight;
            let total_scaled_weight: f32 = definitions
                .iter()
                .filter_map(|definition| match *definition {
                    GridLength::Star(weight) => {
                        let weight = non_negative(weight);
                        (weight > 0.0).then(|| scaled_weight(weight))
                    }
                    _ => None,
                })
                .sum();
            definitions
                .iter()
                .map(|definition| match *definition {
                    GridLength::Auto => "max-content".to_owned(),
                    GridLength::Pixel(value) => {
                        format!("{}px", non_negative(value))
                    }
                    GridLength::Star(weight) => {
                        let weight = non_negative(weight);
                        if weight <= 0.0 || total_scaled_weight <= 0.0 {
                            "0fr".to_owned()
                        } else {
                            // A sum just above one makes CSS treat the factors
                            // as a proportional split rather than a fraction.
                            let normalized =
                                scaled_weight(weight) / total_scaled_weight * (1.0 + 1e-6);
                            format!("{normalized}fr")
                        }
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}

/// Zero-based row/column index clamped to the effective track count.
fn clamp_index(index: i32, count: usize) -> i32 {
    let last = (count.max(1) - 1) as i32;
    index.clamp(0, last)
}

/// Start grid line (one-based) for a zero-based index.
fn start_line(index: i32, count: usize) -> i16 {
    (clamp_index(index, count) + 1) as i16
}

/// End grid line (exclusive) for a zero-based index and span. The span is at
/// least one track and stops at the last track.
fn end_line(index: i32, span: i32, count: usize) -> i16 {
    let count = count.max(1);
    let start = clamp_index(index, count);
    let remaining = (count as i32) - start;
    let span = span.clamp(1, remaining);
    (start + span + 1) as i16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::{TextBlockSettings, TextWrapping, fluent_text_block};
    use nsh_core::{
        ApproxTextEngine, Borders, Bounds, Color, Core, EventKind, EventPayload, MountItem, Points,
        Size,
        element::{LayoutDirection, Root},
        platform::Appearance,
    };
    use std::collections::{HashMap, HashSet};

    const EPSILON: f32 = 0.01;

    #[derive(Clone, Copy, Debug)]
    struct StyleSample {
        background: Color,
        borders: Borders,
        corner_radius: Corners<Option<Points>>,
        overflow_hidden: bool,
    }

    /// Accumulated mount state across incremental batches.
    #[derive(Default)]
    struct Tree {
        labels: HashMap<u32, String>,
        frames: HashMap<u32, Bounds<Points>>,
        styles: HashMap<u32, StyleSample>,
        overflow: HashMap<u32, Option<Bounds<Points>>>,
        parents: HashMap<u32, u32>,
        children: HashMap<u32, Vec<u32>>,
        text_nodes: Vec<u32>,
        removed: HashSet<u32>,
        animated: bool,
    }

    impl Tree {
        fn apply(&mut self, items: &[MountItem]) {
            for item in items {
                match item {
                    MountItem::ViewProps { id, props } => {
                        if let Some(label) = &props.accessibility.label {
                            self.labels.insert(*id, label.to_string());
                        }
                    }
                    MountItem::AccessibilityLabel {
                        id,
                        label: Some(label),
                    } => {
                        self.labels.insert(*id, label.to_string());
                    }
                    MountItem::Frame { id, frame } => {
                        self.frames.insert(*id, *frame);
                    }
                    MountItem::Text { id, .. } => self.text_nodes.push(*id),
                    MountItem::ViewStyle { id, style } => {
                        self.styles.insert(
                            *id,
                            StyleSample {
                                background: style.background_color,
                                borders: style.borders,
                                corner_radius: style.corner_radius,
                                overflow_hidden: style.overflow_hidden,
                            },
                        );
                    }
                    MountItem::Overflow { id, extent } => {
                        self.overflow.insert(*id, *extent);
                    }
                    MountItem::Insert {
                        parent,
                        child,
                        before,
                    } => {
                        self.removed.remove(child);
                        if let Some(old) = self.parents.insert(*child, *parent)
                            && old != *parent
                            && let Some(list) = self.children.get_mut(&old)
                        {
                            list.retain(|c| c != child);
                        }
                        let siblings = self.children.entry(*parent).or_default();
                        siblings.retain(|c| c != child);
                        if let Some(before) = *before
                            && let Some(pos) = siblings.iter().position(|c| c == &before)
                        {
                            siblings.insert(pos, *child);
                        } else {
                            siblings.push(*child);
                        }
                    }
                    MountItem::Remove { id } => {
                        self.removed.insert(*id);
                        if let Some(parent) = self.parents.remove(id)
                            && let Some(list) = self.children.get_mut(&parent)
                        {
                            list.retain(|c| c != id);
                        }
                    }
                    MountItem::Delete { id } => {
                        if let Some(parent) = self.parents.remove(id)
                            && let Some(list) = self.children.get_mut(&parent)
                        {
                            list.retain(|c| c != id);
                        }
                    }
                    MountItem::LayoutAnimation(_)
                    | MountItem::Animation(_)
                    | MountItem::AnimationBindings { .. } => self.animated = true,
                    _ => {}
                }
            }
        }

        fn id(&self, label: &str) -> u32 {
            self.labels
                .iter()
                .find_map(|(id, current)| (current == label).then_some(*id))
                .unwrap_or_else(|| panic!("missing labelled node `{label}`"))
        }

        fn frame_of(&self, id: u32) -> Bounds<Points> {
            *self
                .frames
                .get(&id)
                .unwrap_or_else(|| panic!("missing frame for node {id:?}"))
        }

        fn frame(&self, label: &str) -> Bounds<Points> {
            let mut id = self.id(label);
            let mut frame = self.frame_of(id);
            // Mount frames are relative to the direct superview. Grid wraps
            // every child in an unlabelled clipping cell, so climb through
            // unlabelled ancestors to report the frame relative to the
            // nearest labelled ancestor (the Grid) like before wrappers.
            while let Some(&parent) = self.parents.get(&id) {
                if self.labels.contains_key(&parent) {
                    break;
                }
                let Some(parent_frame) = self.frames.get(&parent).copied() else {
                    break;
                };
                frame.origin.x.0 += parent_frame.origin.x.0;
                frame.origin.y.0 += parent_frame.origin.y.0;
                id = parent;
            }
            frame
        }

        fn style_of(&self, id: u32) -> StyleSample {
            self.styles.get(&id).copied().unwrap_or(StyleSample {
                background: Color::rgba(0, 0, 0, 0),
                borders: Borders::NONE,
                corner_radius: Corners::all(None),
                overflow_hidden: false,
            })
        }

        fn style(&self, label: &str) -> StyleSample {
            self.style_of(self.id(label))
        }

        fn first_label_in_subtree(&self, id: u32) -> Option<String> {
            if let Some(label) = self.labels.get(&id) {
                return Some(label.clone());
            }
            self.children
                .get(&id)
                .into_iter()
                .flatten()
                .find_map(|child| self.first_label_in_subtree(*child))
        }

        fn parent_of(&self, label: &str) -> u32 {
            *self
                .parents
                .get(&self.id(label))
                .unwrap_or_else(|| panic!("missing parent for `{label}`"))
        }

        fn order(&self, parent: u32) -> Vec<String> {
            self.children
                .get(&parent)
                .map(|ids| {
                    ids.iter()
                        .map(|id| {
                            self.first_label_in_subtree(*id)
                                .unwrap_or_else(|| format!("{id:?}"))
                        })
                        .collect()
                })
                .unwrap_or_default()
        }
    }

    fn xywh(frame: &Bounds<Points>) -> (f32, f32, f32, f32) {
        (
            frame.origin.x.0,
            frame.origin.y.0,
            frame.size.width.0,
            frame.size.height.0,
        )
    }

    fn assert_rect(tree: &Tree, label: &str, expected: (f32, f32, f32, f32), tolerance: f32) {
        let actual = xywh(&tree.frame(label));
        assert!(
            (actual.0 - expected.0).abs() <= tolerance
                && (actual.1 - expected.1).abs() <= tolerance
                && (actual.2 - expected.2).abs() <= tolerance
                && (actual.3 - expected.3).abs() <= tolerance,
            "`{label}`: {actual:?} vs {expected:?} (tolerance {tolerance})"
        );
    }

    fn assert_frame(tree: &Tree, label: &str, expected: (f32, f32, f32, f32)) {
        assert_rect(tree, label, expected, EPSILON);
    }

    fn test_core() -> Core<ApproxTextEngine> {
        Core::new(
            ApproxTextEngine,
            Size {
                width: Points(640.0),
                height: Points(640.0),
            },
        )
    }

    fn flush(core: &mut Core<ApproxTextEngine>, tree: &mut Tree) -> usize {
        let mut batches = 0;
        while let Some(batch) = core.commit() {
            batches += 1;
            tree.apply(&batch.items);
        }
        batches
    }

    #[test]
    fn settings_defaults_and_length_sanitization_follow_winui() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let settings = GridSettings::new();
        assert!(settings.row_definitions.is_empty());
        assert!(settings.column_definitions.is_empty());
        assert_eq!(settings.row_spacing.get_untracked(), 0.0);
        assert_eq!(settings.column_spacing.get_untracked(), 0.0);
        assert_eq!(settings.padding.get_untracked(), Edges::all(0.0_f32));
        assert!(settings.border_brush.is_none());
        assert_eq!(
            settings.border_thickness.get_untracked(),
            Edges::all(0.0_f32)
        );
        assert_eq!(
            settings.corner_radius.get_untracked(),
            Corners::all(0.0_f32)
        );
        assert!(settings.background.is_none());

        assert_eq!(GridLength::default(), GridLength::Star(1.0));
        assert_eq!(GridLength::auto(), GridLength::Auto);
        assert_eq!(GridLength::star(2.0), GridLength::Star(2.0));
        assert_eq!(GridLength::pixel(48.0), GridLength::Pixel(48.0));

        assert_eq!(axis_template(&[]), "1fr");
        assert_eq!(
            axis_template(&[
                GridLength::pixel(50.0),
                GridLength::auto(),
                GridLength::star(2.5),
            ]),
            "50px max-content 1.000001fr"
        );
        assert_eq!(
            axis_template(&[
                GridLength::star(0.25),
                GridLength::star(0.25),
                GridLength::star(0.0),
            ]),
            "0.5000005fr 0.5000005fr 0fr"
        );
        assert_eq!(axis_template(&[GridLength::star(0.0)]), "0fr");
        assert_eq!(axis_template(&[GridLength::pixel(-4.0)]), "0px");
        assert_eq!(axis_template(&[GridLength::star(-2.0)]), "0fr");
        assert_eq!(axis_template(&[GridLength::pixel(f32::NAN)]), "0px");
        assert_eq!(axis_template(&[GridLength::star(f32::INFINITY)]), "0fr");

        assert_eq!(non_negative(12.5), 12.5);
        assert_eq!(non_negative(-1.0), 0.0);
        assert_eq!(non_negative(f32::NAN), 0.0);
        assert_eq!(non_negative(f32::INFINITY), 0.0);

        assert_eq!(effective_track_count(&[]), 1);
        assert_eq!(effective_track_count(&[GridLength::Auto; 3]), 3);

        assert_eq!(start_line(0, 3), 1);
        assert_eq!(start_line(1, 3), 2);
        assert_eq!(start_line(99, 3), 3);
        assert_eq!(start_line(-4, 3), 1);
        assert_eq!(end_line(0, 1, 3), 2);
        assert_eq!(end_line(1, 99, 3), 4);
        assert_eq!(end_line(2, 99, 3), 4);
        assert_eq!(end_line(2, 0, 3), 4);
        assert_eq!(end_line(-1, -5, 3), 2);

        assert_eq!(clamp_z_index(0), 0);
        assert_eq!(clamp_z_index(-7), -7);
        assert_eq!(clamp_z_index(Z_INDEX_LIMIT), Z_INDEX_LIMIT);
        assert_eq!(clamp_z_index(-Z_INDEX_LIMIT), -Z_INDEX_LIMIT);
        assert_eq!(clamp_z_index(i32::MAX), Z_INDEX_LIMIT);
        assert_eq!(clamp_z_index(i32::MIN), -Z_INDEX_LIMIT);

        let built = GridSettings::new()
            .row_definitions([GridLength::pixel(20.0)])
            .column_definitions([GridLength::pixel(30.0), GridLength::auto()])
            .row_spacing(4.0_f32)
            .column_spacing(6.0_f32)
            .padding(Edges::all(2.0_f32))
            .border_brush(AdaptiveColor::rgb(0x111111, 0xEEEEEE))
            .border_thickness_all(1.0_f32)
            .corner_radius(Corners {
                top_left: 1.0,
                top_right: 2.0,
                bottom_right: 3.0,
                bottom_left: 4.0,
            })
            .background(AdaptiveColor::rgb(0xFFFFFF, 0x000000));
        assert_eq!(built.row_definitions.len(), 1);
        assert_eq!(built.column_definitions.len(), 2);
        assert_eq!(built.row_spacing.get_untracked(), 4.0);
        assert_eq!(built.column_spacing.get_untracked(), 6.0);
        assert_eq!(built.padding.get_untracked(), Edges::all(2.0_f32));
        assert!(built.border_brush.is_some());
        assert_eq!(built.border_thickness.get_untracked(), Edges::all(1.0_f32));
        assert_eq!(
            built.corner_radius.get_untracked(),
            Corners {
                top_left: 1.0,
                top_right: 2.0,
                bottom_right: 3.0,
                bottom_left: 4.0,
            }
        );
        assert!(built.background.is_some());
    }

    #[component]
    fn GallerySpecimen() -> impl IntoElement {
        let block = |label: &'static str, color: AdaptiveColor| {
            view().label(label).w(px(50.0)).h(px(50.0)).bg(color)
        };
        view().flex_row().items_start().child(
            fluent_grid(
                GridSettings::new()
                    .column_definitions([
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                    ])
                    .row_definitions([
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                    ])
                    .column_spacing(8.0_f32)
                    .row_spacing(8.0_f32)
                    .background(AdaptiveColor::rgb(0x808080, 0x808080)),
                |grid| {
                    grid.child_at(
                        0_i32,
                        0_i32,
                        block("red", AdaptiveColor::rgb(0xFF0000, 0xFF0000)),
                    )
                    .child_at(
                        1_i32,
                        0_i32,
                        block("blue", AdaptiveColor::rgb(0x0000FF, 0x0000FF)),
                    )
                    .child_at(
                        0_i32,
                        1_i32,
                        block("green", AdaptiveColor::rgb(0x008000, 0x008000)),
                    )
                    .child_at(
                        1_i32,
                        1_i32,
                        block("yellow", AdaptiveColor::rgb(0xFFFF00, 0xFFFF00)),
                    )
                },
            )
            .label("gallery")
            .w(px(240.0))
            .h(px(160.0)),
        )
    }

    #[test]
    fn gallery_pixel_grid_places_cells_with_spacing() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GallerySpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "gallery", (0.0, 0.0, 240.0, 160.0));
        assert_frame(&tree, "red", (0.0, 0.0, 50.0, 50.0));
        assert_frame(&tree, "blue", (0.0, 58.0, 50.0, 50.0));
        assert_frame(&tree, "green", (58.0, 0.0, 50.0, 50.0));
        assert_frame(&tree, "yellow", (58.0, 58.0, 50.0, 50.0));

        let style = tree.style("gallery");
        assert_eq!(
            style.background,
            Color::rgba(128, 128, 128, 255),
            "Gray background"
        );
        assert!(style.overflow_hidden, "Grid clips content to its bounds");
        assert!(!tree.animated);
    }

    #[component]
    fn OverflowingGallerySpacingSpecimen() -> impl IntoElement {
        fluent_grid(
            GridSettings::new()
                .column_definitions([
                    GridLength::pixel(50.0),
                    GridLength::pixel(50.0),
                    GridLength::pixel(50.0),
                ])
                .row_definitions([
                    GridLength::pixel(50.0),
                    GridLength::pixel(50.0),
                    GridLength::pixel(50.0),
                ])
                .column_spacing(16.0_f32)
                .row_spacing(16.0_f32)
                .background(AdaptiveColor::rgb(0x808080, 0x808080)),
            |grid| {
                grid.child_at(
                    2_i32,
                    0_i32,
                    view()
                        .label("clipped-red")
                        .w(px(50.0))
                        .h(px(50.0))
                        .bg(AdaptiveColor::rgb(0xFF0000, 0xFF0000)),
                )
            },
        )
        .label("clipped-grid")
        .w(px(240.0))
        .h(px(160.0))
    }

    #[test]
    fn fixed_tracks_and_spacing_beyond_the_grid_are_clipped_at_the_grid_bounds() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<OverflowingGallerySpacingSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Three 50 DIP rows and two 16 DIP gaps need 182 DIP, so row 2 is
        // arranged at 132 with a 50 DIP slot that ends 22 DIP below the
        // 160 DIP Grid. WinUI still arranges the child there and clips it to
        // the Grid layout slot; NSH clips with overflow: hidden.
        assert_frame(&tree, "clipped-grid", (0.0, 0.0, 240.0, 160.0));
        assert_frame(&tree, "clipped-red", (0.0, 132.0, 50.0, 50.0));
        assert!(
            tree.style("clipped-grid").overflow_hidden,
            "the overflowing row must be clipped to the Grid bounds"
        );
        assert!(!tree.animated);
    }

    #[component]
    fn SpanSpecimen() -> impl IntoElement {
        view().flex_row().items_start().child(
            fluent_grid(
                GridSettings::new()
                    .column_definitions([
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                    ])
                    .row_definitions([
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                        GridLength::pixel(50.0),
                    ])
                    .column_spacing(8.0_f32)
                    .row_spacing(8.0_f32),
                |grid| {
                    grid.child_spanning(0_i32, 0_i32, 1_i32, 3_i32, view().label("wide-span"))
                        .child_spanning(0_i32, 2_i32, 3_i32, 1_i32, view().label("tall-span"))
                },
            )
            .label("spans")
            .w(px(240.0))
            .h(px(160.0)),
        )
    }

    #[test]
    fn spans_add_gaps_between_the_tracks_they_cover() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<SpanSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "spans", (0.0, 0.0, 240.0, 160.0));
        // Three 50 DIP columns plus two 8 DIP gaps.
        assert_frame(&tree, "wide-span", (0.0, 0.0, 166.0, 50.0));
        // Column 2 starts at 50 + 8 + 50 + 8 = 116; three rows plus gaps.
        assert_frame(&tree, "tall-span", (116.0, 0.0, 50.0, 166.0));
    }

    #[component]
    fn StarSpecimen() -> impl IntoElement {
        view().flex_row().items_start().child(
            fluent_grid(
                GridSettings::new()
                    .column_definitions([
                        GridLength::star(1.0),
                        GridLength::star(2.0),
                        GridLength::pixel(50.0),
                    ])
                    .row_definitions([GridLength::star(1.0)]),
                |grid| {
                    grid.child_at(0_i32, 0_i32, view().label("star-1").size_full())
                        .child_at(0_i32, 1_i32, view().label("star-2").size_full())
                        .child_at(0_i32, 2_i32, view().label("fixed-3").size_full())
                        .child_spanning(
                            0_i32,
                            0_i32,
                            1_i32,
                            2_i32,
                            view().label("star-span").h(px(20.0)).w_full(),
                        )
                },
            )
            .label("stars")
            .w(px(300.0))
            .h(px(100.0)),
        )
    }

    #[test]
    fn star_tracks_distribute_space_by_weight_and_span_the_gap_area() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<StarSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "stars", (0.0, 0.0, 300.0, 100.0));
        // Remaining 250 DIPs after the 50 DIP pixel track split 1:2.
        assert_rect(&tree, "star-1", (0.0, 0.0, 250.0 / 3.0, 100.0), 1.0);
        assert_rect(&tree, "star-2", (250.0 / 3.0, 0.0, 500.0 / 3.0, 100.0), 1.0);
        assert_frame(&tree, "fixed-3", (250.0, 0.0, 50.0, 100.0));
        assert_rect(&tree, "star-span", (0.0, 0.0, 250.0, 20.0), 1.0);
    }

    #[component]
    fn SubUnitStarSpecimen() -> impl IntoElement {
        fluent_grid(
            GridSettings::new()
                .column_definitions([
                    GridLength::star(0.25),
                    GridLength::pixel(50.0),
                    GridLength::star(0.25),
                ])
                .row_definitions([GridLength::star(0.25), GridLength::star(0.25)]),
            |grid| {
                grid.child_at(0_i32, 0_i32, view().label("small-a").size_full())
                    .child_at(0_i32, 1_i32, view().label("small-fixed").size_full())
                    .child_at(0_i32, 2_i32, view().label("small-b").size_full())
                    .child_at(1_i32, 0_i32, view().label("small-row-2").size_full())
            },
        )
        .label("small-stars")
        .w(px(300.0))
        .h(px(200.0))
    }

    #[test]
    fn star_weights_below_one_fill_the_available_space_like_winui() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<SubUnitStarSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "small-stars", (0.0, 0.0, 300.0, 200.0));
        // 0.25* + 0.25* are normalized against each other: the 250 DIP
        // remaining after the 50 DIP track splits 125 / 125, and the two
        // 0.25* rows split the 200 DIP height 100 / 100.
        assert_rect(&tree, "small-a", (0.0, 0.0, 125.0, 100.0), 0.01);
        assert_rect(&tree, "small-fixed", (125.0, 0.0, 50.0, 100.0), 0.01);
        assert_rect(&tree, "small-b", (175.0, 0.0, 125.0, 100.0), 0.01);
        assert_rect(&tree, "small-row-2", (0.0, 100.0, 125.0, 100.0), 0.01);
        assert!(!tree.animated);
    }

    #[component]
    fn AutoSpecimen() -> impl IntoElement {
        let grid = fluent_grid(
            GridSettings::new()
                .column_definitions([GridLength::auto(), GridLength::star(1.0)])
                .row_definitions([GridLength::auto(), GridLength::star(1.0)]),
            |grid| {
                grid.child_at(
                    0_i32,
                    0_i32,
                    view().label("auto-cell").w(px(80.0)).h(px(30.0)),
                )
                .child_at(
                    0_i32,
                    1_i32,
                    view().label("star-cell").w(px(40.0)).h(px(20.0)),
                )
                .child_at(1_i32, 1_i32, view().label("fill-cell"))
            },
        );
        view()
            .flex_row()
            .items_start()
            .child(grid.label("auto-grid").w(px(300.0)).h(px(100.0)))
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([GridLength::auto()])
                        .row_definitions([GridLength::auto()]),
                    |grid| {
                        grid.child(
                            fluent_text_block(
                                "A long wrapping sentence in an Auto column should stay on one natural line",
                                TextBlockSettings::new().wrapping(TextWrapping::Wrap),
                            ),
                        )
                    },
                )
                .label("text-grid"),
            )
    }

    #[test]
    fn auto_tracks_size_to_content_and_star_tracks_take_the_rest() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AutoSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "auto-grid", (0.0, 0.0, 300.0, 100.0));
        // Auto column is the 80 DIP content width; the star column gets 220.
        assert_frame(&tree, "auto-cell", (0.0, 0.0, 80.0, 30.0));
        assert_frame(&tree, "star-cell", (80.0, 0.0, 40.0, 20.0));
        // Auto row is 30 DIPs tall; the star row gets the remaining 70.
        assert_frame(&tree, "fill-cell", (80.0, 30.0, 220.0, 70.0));

        let text = *tree.text_nodes.last().expect("text node");
        let text_frame = xywh(&tree.frame_of(text));
        assert!(
            text_frame.2 > 300.0,
            "Auto column must measure wrapping text at its natural width, got {}",
            text_frame.2
        );
        assert!(
            text_frame.3 < 40.0,
            "Auto column text must stay on one line, got height {}",
            text_frame.3
        );
    }

    #[component]
    fn EmptyGridsSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([GridLength::pixel(50.0), GridLength::pixel(50.0)])
                        .row_definitions([GridLength::pixel(20.0), GridLength::pixel(30.0)])
                        .column_spacing(10.0_f32)
                        .row_spacing(5.0_f32),
                    |grid| grid,
                )
                .label("empty-fixed"),
            )
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([GridLength::pixel(50.0), GridLength::pixel(50.0)])
                        .column_spacing(10.0_f32),
                    |grid| grid,
                )
                .label("empty-columns-only"),
            )
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([GridLength::star(1.0), GridLength::auto()])
                        .row_definitions([GridLength::star(1.0)]),
                    |grid| grid,
                )
                .label("empty-star"),
            )
            .child(fluent_grid(GridSettings::new(), |grid| grid).label("empty-none"))
    }

    #[test]
    fn empty_grid_reports_fixed_track_and_spacing_size_but_star_tracks_size_to_zero() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<EmptyGridsSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // 50 + 10 + 50 = 110 wide; 20 + 5 + 30 = 55 tall.
        assert_frame(&tree, "empty-fixed", (0.0, 0.0, 110.0, 55.0));
        // Implicit 1* row has 0 content height; fixed columns still report 110.
        assert_frame(&tree, "empty-columns-only", (0.0, 55.0, 110.0, 0.0));
        // Star / Auto tracks without content are 0 × 0.
        assert_rect(&tree, "empty-star", (0.0, 55.0, 0.0, 0.0), 0.01);
        assert_rect(&tree, "empty-none", (0.0, 55.0, 0.0, 0.0), 0.01);
        assert!(!tree.animated);
    }

    #[component]
    fn NoDefinitionsSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_grid(GridSettings::new(), |grid| {
                    grid.child(view().label("short-a").w(px(100.0)).h(px(60.0)))
                        .child(view().label("short-b").w(px(40.0)).h(px(80.0)))
                })
                .label("shortcut"),
            )
            .child(fluent_grid(GridSettings::new(), |grid| grid).label("shortcut-empty"))
    }

    #[test]
    fn empty_definitions_shortcut_overlaps_children_and_sizes_to_the_largest() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<NoDefinitionsSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Desired size is the per-axis maximum of the children (not the sum).
        assert_frame(&tree, "shortcut", (0.0, 0.0, 100.0, 80.0));
        // Both children share the single cell; WinUI's shortcut overlaps them.
        assert_frame(&tree, "short-a", (0.0, 0.0, 100.0, 60.0));
        assert_frame(&tree, "short-b", (0.0, 0.0, 40.0, 80.0));
        assert_frame(&tree, "shortcut-empty", (0.0, 80.0, 0.0, 0.0));
        assert!(!tree.animated);
    }

    #[component]
    fn ChromeSpecimen() -> impl IntoElement {
        view().flex_row().items_start().child(
            fluent_grid(
                GridSettings::new()
                    .column_definitions([GridLength::star(1.0), GridLength::pixel(40.0)])
                    .row_definitions([GridLength::star(1.0)])
                    .padding_all(10.0_f32)
                    .border_thickness_all(1.0_f32)
                    .border_brush(AdaptiveColor::rgb(0x112233, 0xAABBCC))
                    .corner_radius(Corners {
                        top_left: 8.0,
                        top_right: 4.0,
                        bottom_right: 2.0,
                        bottom_left: 6.0,
                    })
                    .background(AdaptiveColor::rgb(0xFF0000, 0x00FF00)),
                |grid| {
                    grid.child_at(0_i32, 0_i32, view().label("chrome-a"))
                        .child_at(0_i32, 1_i32, view().label("chrome-b"))
                },
            )
            .label("chrome")
            .w(px(120.0))
            .h(px(100.0)),
        )
    }

    #[test]
    fn padding_border_background_and_corner_radius_apply_around_the_grid() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ChromeSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // 120 × 100 minus 2 × (10 padding + 1 border) leaves 98 × 78 at (11, 11).
        assert_frame(&tree, "chrome-a", (11.0, 11.0, 58.0, 78.0));
        assert_frame(&tree, "chrome-b", (69.0, 11.0, 40.0, 78.0));

        let style = tree.style("chrome");
        assert_eq!(style.background, Color::rgba(255, 0, 0, 255));
        assert_eq!(style.borders.widths, Edges::all(Points(1.0)));
        assert_eq!(
            style.borders.colors,
            [Color::rgba(0x11, 0x22, 0x33, 255); 4]
        );
        assert_eq!(
            style.corner_radius,
            Corners {
                top_left: Some(Points(8.0)),
                top_right: Some(Points(4.0)),
                bottom_right: Some(Points(2.0)),
                bottom_left: Some(Points(6.0)),
            }
        );
        assert!(
            style.overflow_hidden,
            "Grid clips content to its layout bounds"
        );

        core.set_appearance(Appearance::Dark);
        flush(&mut core, &mut tree);
        let dark = tree.style("chrome");
        assert_eq!(dark.background, Color::rgba(0, 255, 0, 255));
        assert_eq!(dark.borders.colors, [Color::rgba(0xAA, 0xBB, 0xCC, 255); 4]);
        assert!(!tree.animated);
    }

    #[component]
    fn NullBrushSpecimen() -> impl IntoElement {
        fluent_grid(
            GridSettings::new()
                .column_definitions([GridLength::pixel(40.0)])
                .row_definitions([GridLength::pixel(20.0)])
                .border_thickness_all(3.0_f32),
            |grid| grid.child(view().label("null-brush-child")),
        )
        .label("null-brush")
    }

    #[test]
    fn null_border_brush_paints_nothing_but_still_reserves_layout_space() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<NullBrushSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "null-brush-child", (3.0, 3.0, 40.0, 20.0));
        let style = tree.style("null-brush");
        assert!(
            style
                .borders
                .colors
                .iter()
                .all(|color| color.to_f64().3 == 0.0),
            "null BorderBrush must leave transparent border colours: {:?}",
            style.borders.colors
        );
        assert_eq!(style.borders.widths, Edges::all(Points(3.0)));
    }

    #[component]
    fn PlacementSpecimen() -> impl IntoElement {
        view().flex_row().items_start().child(
            fluent_grid(
                GridSettings::new()
                    .column_definitions([
                        GridLength::pixel(40.0),
                        GridLength::pixel(40.0),
                        GridLength::pixel(40.0),
                    ])
                    .row_definitions([GridLength::pixel(30.0), GridLength::pixel(30.0)]),
                |grid| {
                    grid.child_at(
                        -5_i32,
                        -2_i32,
                        view().label("low-clamp").w(px(20.0)).h(px(10.0)),
                    )
                    .child_spanning(
                        99_i32,
                        1_i32,
                        9_i32,
                        9_i32,
                        view().label("high-clamp").w_full().h_full(),
                    )
                    .child_spanning(
                        0_i32,
                        0_i32,
                        5_i32,
                        5_i32,
                        view().label("span-all").w_full().h_full(),
                    )
                    .child_with_z(
                        1_i32,
                        2_i32,
                        1_i32,
                        1_i32,
                        -2_i32,
                        view().label("below").w(px(20.0)).h(px(10.0)),
                    )
                    .child_at(1_i32, 2_i32, view().label("first").w(px(20.0)).h(px(10.0)))
                    .child_at(1_i32, 2_i32, view().label("second").w(px(20.0)).h(px(10.0)))
                    .child_with_z(
                        1_i32,
                        2_i32,
                        1_i32,
                        1_i32,
                        5_i32,
                        view().label("top").w(px(20.0)).h(px(10.0)),
                    )
                },
            )
            .label("placement")
            .w(px(120.0))
            .h(px(60.0)),
        )
    }

    #[test]
    fn out_of_range_placement_clamps_to_the_effective_tracks() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<PlacementSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "placement", (0.0, 0.0, 120.0, 60.0));
        // Negative indices clamp to row 0 / column 0.
        assert_frame(&tree, "low-clamp", (0.0, 0.0, 20.0, 10.0));
        // Row 99 clamps to the last row (index 1); its span clamps to 1.
        // Column 1 spans the remaining 2 tracks: 40 + 40 = 80.
        assert_frame(&tree, "high-clamp", (40.0, 30.0, 80.0, 30.0));
        // Spans 5 × 5 clamp to all 2 rows × 3 columns.
        assert_frame(&tree, "span-all", (0.0, 0.0, 120.0, 60.0));

        // All four overlap in row 1, column 2 (x = 80, y = 30).
        assert_frame(&tree, "below", (80.0, 30.0, 20.0, 10.0));
        assert_frame(&tree, "first", (80.0, 30.0, 20.0, 10.0));
        assert_frame(&tree, "second", (80.0, 30.0, 20.0, 10.0));
        assert_frame(&tree, "top", (80.0, 30.0, 20.0, 10.0));

        let placement = tree.id("placement");
        let order = tree.order(placement);
        assert_eq!(
            order,
            [
                "below",
                "low-clamp",
                "high-clamp",
                "span-all",
                "first",
                "second",
                "top",
            ],
            "lower ZIndex goes behind; equal ZIndex keeps declaration order"
        );
        assert!(!tree.animated);
    }

    #[component]
    fn ReactivePlacementSpecimen() -> impl IntoElement {
        let row = signal(0_i32);
        let column = signal(0_i32);
        let row_span = signal(1_i32);
        let column_span = signal(1_i32);
        let z_index = signal(0_i32);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([
                            GridLength::pixel(50.0),
                            GridLength::pixel(50.0),
                            GridLength::pixel(50.0),
                        ])
                        .row_definitions([GridLength::pixel(40.0), GridLength::pixel(40.0)]),
                    |grid| {
                        grid.child_with_z(
                            row,
                            column,
                            row_span,
                            column_span,
                            z_index,
                            view().label("moving").w(px(30.0)).h(px(20.0)),
                        )
                        .child_at(
                            0_i32,
                            0_i32,
                            view().label("fixed").w(px(30.0)).h(px(20.0)),
                        )
                    },
                )
                .label("reactive-placement")
                .w(px(150.0))
                .h(px(80.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Move")
                    .on_press(move || {
                        row.set(1);
                        column.set(2);
                        row_span.set(1);
                        column_span.set(1);
                        z_index.set(2);
                    }),
            )
    }

    #[test]
    fn reactive_placement_and_z_index_update_without_animation() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ReactivePlacementSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "moving", (0.0, 0.0, 30.0, 20.0));
        assert_frame(&tree, "fixed", (0.0, 0.0, 30.0, 20.0));
        let grid = tree.id("reactive-placement");
        assert_eq!(tree.order(grid), ["moving", "fixed"]);
        assert!(!tree.animated);

        let move_button = tree.id("Move");
        assert!(core.component_event(move_button, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "moving", (100.0, 40.0, 30.0, 20.0));
        assert_frame(&tree, "fixed", (0.0, 0.0, 30.0, 20.0));
        assert_eq!(
            tree.order(grid),
            ["fixed", "moving"],
            "raising ZIndex moves the child above its sibling"
        );
        assert!(
            !tree.animated,
            "reactive placement and ZIndex changes must not animate"
        );
    }

    #[component]
    fn ReactiveStyleSpecimen() -> impl IntoElement {
        let column_spacing = signal(0.0_f32);
        let row_spacing = signal(0.0_f32);
        let padding = signal(0.0_f32);
        let border = signal(0.0_f32);
        let corner = signal(0.0_f32);
        let warm = signal(true);

        let padding_prop: Prop<Edges<f32>> = computed(move || Edges::all(padding.get())).into();
        let border_prop: Prop<Edges<f32>> = computed(move || Edges::all(border.get())).into();
        let corner_prop: Prop<Corners<f32>> = computed(move || Corners::all(corner.get())).into();
        let background: Prop<AdaptiveColor> = computed(move || {
            if warm.get() {
                AdaptiveColor::rgb(0xFF0000, 0x00FF00)
            } else {
                AdaptiveColor::rgb(0x0000FF, 0xFFFF00)
            }
        })
        .into();

        view()
            .flex_col()
            .items_start()
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([GridLength::pixel(40.0), GridLength::pixel(40.0)])
                        .row_definitions([GridLength::pixel(30.0), GridLength::pixel(30.0)])
                        .column_spacing(column_spacing)
                        .row_spacing(row_spacing)
                        .padding(padding_prop)
                        .border_thickness(border_prop)
                        .border_brush(AdaptiveColor::rgb(0x000000, 0xFFFFFF))
                        .corner_radius(corner_prop)
                        .background(background),
                    |grid| {
                        grid.child_at(0_i32, 0_i32, view().label("r-a"))
                            .child_at(0_i32, 1_i32, view().label("r-b"))
                            .child_at(1_i32, 0_i32, view().label("r-c"))
                    },
                )
                .label("reactive-style")
                .w(px(140.0))
                .h(px(120.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Restyle")
                    .on_press(move || {
                        column_spacing.set(10.0);
                        row_spacing.set(5.0);
                        padding.set(6.0);
                        border.set(2.0);
                        corner.set(4.0);
                        warm.set(false);
                    }),
            )
    }

    #[test]
    fn reactive_spacing_padding_border_corner_and_background_update_without_animation() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ReactiveStyleSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "r-a", (0.0, 0.0, 40.0, 30.0));
        assert_frame(&tree, "r-b", (40.0, 0.0, 40.0, 30.0));
        assert_frame(&tree, "r-c", (0.0, 30.0, 40.0, 30.0));
        assert_eq!(
            tree.style("reactive-style").background,
            Color::rgba(255, 0, 0, 255)
        );
        assert!(!tree.animated);

        let restyle = tree.id("Restyle");
        assert!(core.component_event(restyle, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);

        // Border 2 + padding 6 = 8 DIP inset; column 1 x = 8 + 40 + 10 = 58;
        // row 1 y = 8 + 30 + 5 = 43.
        assert_frame(&tree, "r-a", (8.0, 8.0, 40.0, 30.0));
        assert_frame(&tree, "r-b", (58.0, 8.0, 40.0, 30.0));
        assert_frame(&tree, "r-c", (8.0, 43.0, 40.0, 30.0));
        let style = tree.style("reactive-style");
        assert_eq!(style.background, Color::rgba(0, 0, 255, 255));
        assert_eq!(style.borders.widths, Edges::all(Points(2.0)));
        assert_eq!(style.corner_radius, Corners::all(Some(Points(4.0))));

        core.set_appearance(Appearance::Dark);
        flush(&mut core, &mut tree);
        assert_eq!(
            tree.style("reactive-style").background,
            Color::rgba(255, 255, 0, 255)
        );
        assert_eq!(
            tree.style("reactive-style").borders.colors,
            [Color::rgba(255, 255, 255, 255); 4]
        );
        assert!(
            !tree.animated,
            "reactive layout, style and appearance changes must not animate"
        );
    }

    #[component]
    fn ImplicitAndZeroStarSpecimen() -> impl IntoElement {
        view()
            .flex_row()
            .items_start()
            .child(
                fluent_grid(
                    GridSettings::new()
                        .row_definitions([GridLength::pixel(30.0), GridLength::pixel(30.0)])
                        .row_spacing(10.0_f32),
                    |grid| grid.child_at(0_i32, 0_i32, view().label("implicit-col")),
                )
                .label("rows-only")
                .w(px(100.0))
                .h(px(80.0)),
            )
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([GridLength::pixel(40.0), GridLength::pixel(40.0)])
                        .column_spacing(10.0_f32),
                    |grid| grid.child_at(0_i32, 0_i32, view().label("implicit-row")),
                )
                .label("columns-only")
                .w(px(100.0))
                .h(px(80.0)),
            )
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([GridLength::star(0.0), GridLength::star(1.0)])
                        .row_definitions([GridLength::pixel(20.0)]),
                    |grid| {
                        grid.child_at(0_i32, 0_i32, view().label("zero-star").size_full())
                            .child_at(0_i32, 1_i32, view().label("one-star").size_full())
                    },
                )
                .label("zero-star-grid")
                .w(px(100.0))
                .h(px(20.0)),
            )
    }

    #[test]
    fn a_missing_axis_is_one_implicit_star_track_and_zero_star_takes_no_share() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ImplicitAndZeroStarSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Frames are relative to each superview: the flex row places the
        // three grids at x = 0, 100 and 200.
        // Rows only: the implicit column is 1* and fills the 100 DIP grid.
        assert_frame(&tree, "rows-only", (0.0, 0.0, 100.0, 80.0));
        assert_frame(&tree, "implicit-col", (0.0, 0.0, 100.0, 30.0));
        // Columns only: the implicit row is 1* and fills the 80 DIP grid.
        assert_frame(&tree, "columns-only", (100.0, 0.0, 100.0, 80.0));
        assert_frame(&tree, "implicit-row", (0.0, 0.0, 40.0, 80.0));
        // Star(0) receives no share while the 1* track takes all 100 DIPs.
        assert_frame(&tree, "zero-star-grid", (200.0, 0.0, 100.0, 20.0));
        assert_rect(&tree, "zero-star", (0.0, 0.0, 0.0, 20.0), 1.0);
        assert_rect(&tree, "one-star", (0.0, 0.0, 100.0, 20.0), 1.0);
    }

    #[component]
    fn RtlSpecimen() -> impl IntoElement {
        view()
            .direction(LayoutDirection::Rtl)
            .w(px(300.0))
            .h(px(300.0))
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([GridLength::pixel(30.0), GridLength::pixel(70.0)])
                        .row_definitions([GridLength::pixel(20.0)]),
                    |grid| {
                        grid.child_at(
                            0_i32,
                            0_i32,
                            view().label("rtl-col-0").w(px(30.0)).h(px(20.0)),
                        )
                        .child_at(
                            0_i32,
                            1_i32,
                            view().label("rtl-col-1").w(px(70.0)).h(px(20.0)),
                        )
                    },
                )
                .label("rtl-grid")
                .w(px(300.0))
                .h(px(20.0)),
            )
    }

    #[test]
    fn rtl_layout_mirrors_columns() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<RtlSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "rtl-grid", (0.0, 0.0, 300.0, 20.0));
        assert_frame(&tree, "rtl-col-0", (270.0, 0.0, 30.0, 20.0));
        assert_frame(&tree, "rtl-col-1", (200.0, 0.0, 70.0, 20.0));
        assert!(!tree.animated);
    }

    #[component]
    fn CellClipSpecimen() -> impl IntoElement {
        fluent_grid(
            GridSettings::new()
                .column_definitions([GridLength::pixel(50.0), GridLength::pixel(50.0)])
                .row_definitions([GridLength::pixel(20.0), GridLength::pixel(20.0)]),
            |grid| {
                grid.child_at(
                    0_i32,
                    0_i32,
                    view().label("wide-cell").w(px(80.0)).h(px(20.0)),
                )
                .child_at(
                    1_i32,
                    1_i32,
                    view().label("tall-cell").w(px(50.0)).h(px(40.0)),
                )
            },
        )
        .label("cell-clip-grid")
        .w(px(100.0))
        .h(px(40.0))
    }

    #[test]
    fn children_larger_than_their_cells_are_clipped_to_the_cell_bounds() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<CellClipSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Each child keeps its unclipped arranged size (80x20, 50x40) while
        // its unlabelled cell wrapper is the cell size and clips to it.
        assert_frame(&tree, "cell-clip-grid", (0.0, 0.0, 100.0, 40.0));
        assert_frame(&tree, "wide-cell", (0.0, 0.0, 80.0, 20.0));
        assert_frame(&tree, "tall-cell", (50.0, 20.0, 50.0, 40.0));
        assert!(tree.style("cell-clip-grid").overflow_hidden);

        let wide_cell = tree.parent_of("wide-cell");
        assert!(
            tree.style_of(wide_cell).overflow_hidden,
            "the child cell must clip to its bounds"
        );
        let wide_wrapper = xywh(&tree.frame_of(wide_cell));
        assert!(
            (wide_wrapper.0 - 0.0).abs() <= EPSILON
                && (wide_wrapper.1 - 0.0).abs() <= EPSILON
                && (wide_wrapper.2 - 50.0).abs() <= EPSILON
                && (wide_wrapper.3 - 20.0).abs() <= EPSILON,
            "wide cell wrapper: {wide_wrapper:?}"
        );

        let tall_cell = tree.parent_of("tall-cell");
        assert!(
            tree.style_of(tall_cell).overflow_hidden,
            "the child cell must clip to its bounds"
        );
        let tall_wrapper = xywh(&tree.frame_of(tall_cell));
        assert!(
            (tall_wrapper.0 - 50.0).abs() <= EPSILON
                && (tall_wrapper.1 - 20.0).abs() <= EPSILON
                && (tall_wrapper.2 - 50.0).abs() <= EPSILON
                && (tall_wrapper.3 - 20.0).abs() <= EPSILON,
            "tall cell wrapper: {tall_wrapper:?}"
        );
        assert!(!tree.animated);
    }

    #[component]
    fn NestedAndOverflowSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([GridLength::pixel(60.0), GridLength::star(1.0)])
                        .row_definitions([GridLength::pixel(50.0)]),
                    |grid| {
                        grid.child_at(
                            0_i32,
                            1_i32,
                            fluent_grid(
                                GridSettings::new()
                                    .column_definitions([
                                        GridLength::star(1.0),
                                        GridLength::star(1.0),
                                    ])
                                    .row_definitions([GridLength::star(1.0)])
                                    .column_spacing(10.0_f32),
                                |inner| inner.child_at(0_i32, 1_i32, view().label("nested-child")),
                            )
                            .label("nested-grid"),
                        )
                    },
                )
                .label("outer-grid")
                .w(px(200.0))
                .h(px(100.0)),
            )
            .child(
                fluent_grid(
                    GridSettings::new()
                        .column_definitions([GridLength::star(1.0)])
                        .row_definitions([GridLength::pixel(20.0)]),
                    |grid| grid.child(view().label("overwide").w(px(200.0)).h(px(20.0))),
                )
                .label("overflow-grid")
                .w(px(100.0))
                .h(px(20.0)),
            )
    }

    #[test]
    fn nested_grid_lays_out_in_its_cell_and_outer_overflow_is_clipped() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<NestedAndOverflowSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Outer columns: 60 + 140. Nested grid fills column 1's cell.
        assert_frame(&tree, "outer-grid", (0.0, 0.0, 200.0, 100.0));
        assert_frame(&tree, "nested-grid", (60.0, 0.0, 140.0, 50.0));
        // Inner columns split (140 - 10) / 2 = 65; column 1 starts at 75.
        assert_frame(&tree, "nested-child", (75.0, 0.0, 65.0, 50.0));

        // Frames are relative to each superview: the second grid sits below
        // the first in the flex column, and its child keeps its 200 DIP
        // desired width while the Grid clips it to the 100 DIP layout bounds.
        assert_frame(&tree, "overflow-grid", (0.0, 100.0, 100.0, 20.0));
        assert_frame(&tree, "overwide", (0.0, 0.0, 200.0, 20.0));
        assert!(tree.style("overflow-grid").overflow_hidden);
        assert!(!tree.animated);
    }
}
