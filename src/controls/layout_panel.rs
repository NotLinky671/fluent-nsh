//! WinUI's experimental `LayoutPanel`: hosts children through a
//! non-virtualizing `Layout` and adds `Padding`, `BorderBrush`,
//! `BorderThickness`, `CornerRadius` and `Panel.Background`.
//!
//! `LayoutPanel` is a `Panel`, not a `Control`: plain WinUI `LayoutPanel` has
//! no template, visual states, focus handling or animation of its own. It
//! adjusts the available and final sizes by its padding and border thickness,
//! delegates measuring and arranging to its `Layout` (or, with a null layout,
//! measures every child at the available size and arranges every child in the
//! full inner rectangle), then offsets the layout's child slots by the left
//! and top padding and border. The built-in [`StackLayout`] and
//! [`UniformGridLayout`] reproduce the corresponding WinUI layouts; callers
//! can also supply a custom [`NonVirtualizingLayout`].
//!
//! ```ignore
//! use fluent_nsh::controls::{
//!     LayoutPanelSettings, StackLayout, fluent_layout_panel,
//! };
//!
//! let panel = fluent_layout_panel(
//!     LayoutPanelSettings::new()
//!         .layout(StackLayout::new().spacing(8.0_f32))
//!         .padding_all(12.0_f32),
//!     |panel| panel.child(first).child(second),
//! );
//! ```

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use nsh_core::element::{
    AnyElement, ElNode, Element, ElementRef, Interactive, IntoElement, Style, Styled, element_ref,
    watch_measure,
};
use nsh_core::prelude::*;
use nsh_core::{PropertyValue, StyleKey, StyleValue};

/// Layout rounding tolerance, in DIPs, when deciding whether an axis of the
/// root slot took the size reported by the sizer or was constrained by its
/// parent or an explicit size.
const LAYOUT_TOLERANCE: f32 = 1.0;

/// Distance, in DIPs, under which a child's observed origin counts as the
/// CSS start position (no alignment applied by the child itself).
const START_EPSILON: f32 = 0.01;

/// Horizontal offset of a measurement cell from the panel's padding box. Each
/// measurement request moves its cell further left so `watch_measure` sees a
/// new page position even when the child's size does not change.
const MEASURE_OFFSET: f32 = 100_000.0;

/// Stacking and flow direction shared by [`StackLayout`] and
/// [`UniformGridLayout`], matching WinUI's `Orientation`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LayoutOrientation {
    /// Vertical stacking / top-to-bottom flow. This is the default of
    /// [`StackLayout`]; for [`UniformGridLayout`] it means columns flow top to
    /// bottom and wrap left to right.
    #[default]
    Vertical,
    /// Horizontal stacking / left-to-right flow. This is the default of
    /// [`UniformGridLayout`]; for [`StackLayout`] it means children run start
    /// to end.
    Horizontal,
}

/// How [`UniformGridLayout`] distributes leftover space in each line along
/// the minor axis, matching WinUI's `UniformGridLayoutItemsJustification`.
///
/// The default is [`Start`](Self::Start). Justification only applies when the
/// available minor size is finite (not `Infinity`); in an unbounded axis
/// there is no leftover space to distribute.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UniformGridLayoutItemsJustification {
    /// Items start at the line's leading edge (the default).
    #[default]
    Start,
    /// Items are centered in the available minor space.
    Center,
    /// Items end at the line's trailing edge.
    End,
    /// Extra space is split so each item has half a share on either side.
    SpaceAround,
    /// Extra space is placed between items; a single item starts at the edge.
    SpaceBetween,
    /// Extra space is split evenly between the edges and between items.
    SpaceEvenly,
}

/// How [`UniformGridLayout`] stretches items to fill the available minor
/// axis, matching WinUI's `UniformGridLayoutItemsStretch`.
///
/// The default is [`None`](Self::None).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UniformGridLayoutItemsStretch {
    /// Items keep their effective size (the default).
    #[default]
    None,
    /// Items grow on the minor axis so each line fills the available size.
    Fill,
    /// Items grow on both axes by the same ratio as the minor-axis fill.
    Uniform,
}

/// A WinUI non-virtualizing layout hosted by a [`fluent_layout_panel`].
///
/// `measure` receives the panel's inner available size (the panel's available
/// size minus padding and border) and returns the layout's desired inner
/// size. `arrange` receives the panel's inner final size and places children
/// through [`NonVirtualizingLayoutContext::arrange_child`]; it returns the
/// layout's arranged inner size.
///
/// NSH lays out through CSS/Taffy and cannot run a synchronous measure /
/// arrange pass. The panel therefore calls `measure` and `arrange` whenever
/// it needs a layout result and fulfils their child measurement requests
/// through hidden measuring cells. A layout can be called more than once
/// while requested child sizes are being collected; it should be
/// deterministic and free of side effects. Reactive `Prop`s read inside the
/// methods subscribe the panel to them.
pub trait NonVirtualizingLayout {
    /// Measures the layout with `available_size` and returns its desired
    /// inner size. Use [`NonVirtualizingLayoutContext::measure_child`] to
    /// measure children.
    fn measure(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        available_size: Size<f32>,
    ) -> Size<f32>;

    /// Arranges children inside `final_size` and returns the arranged inner
    /// size. Use [`NonVirtualizingLayoutContext::desired_size`] for the
    /// desired size from the last measurement of each child and
    /// [`NonVirtualizingLayoutContext::arrange_child`] to place it.
    fn arrange(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        final_size: Size<f32>,
    ) -> Size<f32>;
}

/// A child measurement constraint: `None` is an unbounded axis (`Infinity`),
/// `Some(length)` a finite non-negative available length in DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MeasureConstraint {
    width: Option<f32>,
    height: Option<f32>,
}

impl MeasureConstraint {
    fn from_size(size: Size<f32>) -> Self {
        Self {
            width: finite_constraint(size.width),
            height: finite_constraint(size.height),
        }
    }
}

/// The panel's context passed to a [`NonVirtualizingLayout`].
///
/// It exposes the children by index (child order is declaration order) and
/// caches measurements by child and available size. Child measurements made
/// during a pass are fulfilled by the panel in later layout rounds; until
/// then `measure_child` returns the last cached desired size (or zero).
pub struct NonVirtualizingLayoutContext<'a> {
    child_count: usize,
    available: Size<f32>,
    cache: &'a [Vec<(MeasureConstraint, Size<f32>)>],
    last: Vec<Option<MeasureConstraint>>,
    requests: Vec<(usize, MeasureConstraint)>,
    missing: Vec<(usize, MeasureConstraint)>,
    slots: Vec<Option<Bounds<f32>>>,
}

impl<'a> NonVirtualizingLayoutContext<'a> {
    fn new(
        child_count: usize,
        available: Size<f32>,
        cache: &'a [Vec<(MeasureConstraint, Size<f32>)>],
    ) -> Self {
        Self {
            child_count,
            available,
            cache,
            last: vec![None; child_count],
            requests: Vec::new(),
            missing: Vec::new(),
            slots: vec![None; child_count],
        }
    }

    /// The number of children in the panel.
    pub fn children_count(&self) -> usize {
        self.child_count
    }

    /// The inner available size of the current measure pass (after padding
    /// and border are removed). During `arrange`, this is the available size
    /// the preceding measure pass received.
    pub fn available_size(&self) -> Size<f32> {
        self.available
    }

    /// The layout origin. It is always `(0, 0)`: a non-virtualizing layout
    /// starts at the first child, like WinUI's `LayoutPanelLayoutContext`.
    pub fn layout_origin(&self) -> Point<f32> {
        Point::new(0.0, 0.0)
    }

    /// Measures a child at `available_size` and returns its desired size.
    ///
    /// Both axes may be unbounded (`f32::INFINITY`, or any non-finite value).
    /// Results are cached per child and constraint; a request not yet
    /// fulfilled returns the child's last cached desired size (or `0 × 0`)
    /// and is measured by the panel before the layout is applied.
    pub fn measure_child(&mut self, index: usize, available_size: Size<f32>) -> Size<f32> {
        if index >= self.child_count {
            return Size::new(0.0, 0.0);
        }
        let constraint = MeasureConstraint::from_size(available_size);
        self.last[index] = Some(constraint);
        if !self.requests.contains(&(index, constraint)) {
            self.requests.push((index, constraint));
        }
        if let Some(desired) = lookup_desired(&self.cache[index], constraint) {
            desired
        } else {
            if !self.missing.contains(&(index, constraint)) {
                self.missing.push((index, constraint));
            }
            fallback_desired(&self.cache[index])
        }
    }

    /// The desired size of a child under the constraint used by its most
    /// recent `measure_child` call in this pass. Before `measure_child` is
    /// called for a child, returns its last cached desired size (or zero).
    pub fn desired_size(&self, index: usize) -> Size<f32> {
        if index >= self.child_count {
            return Size::new(0.0, 0.0);
        }
        if let Some(constraint) = self.last[index]
            && let Some(desired) = lookup_desired(&self.cache[index], constraint)
        {
            return desired;
        }
        fallback_desired(&self.cache[index])
    }

    /// The cached desired size of a child under the constraint this pass
    /// measured it with, if the layout requested a measurement for it.
    fn measured_desired(&self, index: usize) -> Option<Size<f32>> {
        let constraint = self.last.get(index).copied().flatten()?;
        lookup_desired(self.cache.get(index)?, constraint).map(sanitize_size)
    }

    /// Arranges a child into `bounds` in the layout's inner coordinates. The
    /// panel offsets the bounds by the left and top padding and border and
    /// positions the child's cell there. Calling it again for the same child
    /// replaces the previous slot; children without a slot are not arranged
    /// and are hidden.
    pub fn arrange_child(&mut self, index: usize, bounds: Bounds<f32>) {
        if index < self.child_count {
            self.slots[index] = Some(sanitize_bounds(bounds));
        }
    }
}

impl fmt::Debug for NonVirtualizingLayoutContext<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NonVirtualizingLayoutContext")
            .field("children_count", &self.child_count)
            .field("available_size", &self.available)
            .finish_non_exhaustive()
    }
}

/// A type-erased [`NonVirtualizingLayout`] for [`LayoutPanelSettings`].
///
/// Two handles are equal when they point at the same layout allocation.
#[derive(Clone)]
pub struct LayoutPanelLayout(Rc<dyn NonVirtualizingLayout>);

impl LayoutPanelLayout {
    /// Wraps a custom layout.
    pub fn new(layout: impl NonVirtualizingLayout + 'static) -> Self {
        Self(Rc::new(layout))
    }

    /// Wraps an already shared layout.
    pub fn from_rc(layout: Rc<dyn NonVirtualizingLayout>) -> Self {
        Self(layout)
    }

    /// The underlying layout.
    pub fn as_rc(&self) -> &Rc<dyn NonVirtualizingLayout> {
        &self.0
    }
}

impl PartialEq for LayoutPanelLayout {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl fmt::Debug for LayoutPanelLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("LayoutPanelLayout").field(&"..").finish()
    }
}

impl From<Rc<dyn NonVirtualizingLayout>> for LayoutPanelLayout {
    fn from(layout: Rc<dyn NonVirtualizingLayout>) -> Self {
        Self::from_rc(layout)
    }
}

/// WinUI's `StackLayout`: a non-virtualizing layout that stacks children in
/// one vertical or horizontal line with optional [`Spacing`](Self::spacing).
///
/// Orientation defaults to [`LayoutOrientation::Vertical`] and spacing to
/// `0`. Both fields are reactive [`Prop`]s; change them through signals or
/// memos. Negative finite spacing overlaps neighbouring children, like WinUI.
///
/// Like WinUI's `StackLayout`, measurement follows the flow layout
/// algorithm: every child is measured at the available size; the extent's
/// major size uses the (possibly rounded) average of the measured desired
/// sizes and spacing, and its minor size uses the largest desired minor size.
/// Arrangement places each child one line after the previous one and
/// stretches its minor axis to the final panel size (unless the final size
/// is unbounded). The average and rounding reproduce upstream's 100-entry
/// measurement buffer for a single, consistent pass.
#[derive(Clone, Copy, Debug)]
pub struct StackLayout {
    /// `Orientation` (default [`LayoutOrientation::Vertical`]). Reactive.
    pub orientation: Prop<LayoutOrientation>,
    /// `Spacing` between adjacent children in DIPs (default `0`). Reactive.
    pub spacing: Prop<f32>,
}

impl Default for StackLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl StackLayout {
    /// A vertical stack with no spacing.
    pub fn new() -> Self {
        Self {
            orientation: Prop::from(LayoutOrientation::Vertical),
            spacing: Prop::from(0.0_f32),
        }
    }

    /// Sets `Orientation`. Reactive.
    pub fn orientation(mut self, orientation: impl Into<Prop<LayoutOrientation>>) -> Self {
        self.orientation = orientation.into();
        self
    }

    /// Sets `Orientation` to `Horizontal`.
    pub fn horizontal(self) -> Self {
        self.orientation(LayoutOrientation::Horizontal)
    }

    /// Sets `Orientation` to `Vertical`.
    pub fn vertical(self) -> Self {
        self.orientation(LayoutOrientation::Vertical)
    }

    /// Sets `Spacing` in DIPs. Reactive.
    pub fn spacing(mut self, spacing: impl Into<Prop<f32>>) -> Self {
        self.spacing = spacing.into();
        self
    }
}

impl From<StackLayout> for LayoutPanelLayout {
    fn from(layout: StackLayout) -> Self {
        Self::new(layout)
    }
}

impl NonVirtualizingLayout for StackLayout {
    fn measure(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        available_size: Size<f32>,
    ) -> Size<f32> {
        let orientation = stack_scroll_orientation(self.orientation.get());
        let spacing = spacing_value(self.spacing.get());
        stack_layout_measure(context, orientation, spacing, available_size)
    }

    fn arrange(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        final_size: Size<f32>,
    ) -> Size<f32> {
        let orientation = stack_scroll_orientation(self.orientation.get());
        let spacing = spacing_value(self.spacing.get());
        let available_size = context.available_size();
        stack_layout_arrange(context, orientation, spacing, available_size, final_size)
    }
}

/// WinUI's `UniformGridLayout`: a non-virtualizing layout that wraps items in
/// a uniform grid.
///
/// The defaults follow Microsoft's implementation: `Orientation` is
/// [`LayoutOrientation::Horizontal`] (left-to-right, wrapping rows),
/// `MinItemWidth` and `MinItemHeight` are `NaN` (take the first child's
/// desired size), both spacings are `0`, justification is
/// [`UniformGridLayoutItemsJustification::Start`], stretch is
/// [`UniformGridLayoutItemsStretch::None`], and `MaximumRowsOrColumns` is
/// `-1` (unlimited). Every field is a reactive [`Prop`].
///
/// Unlike a CSS grid, the effective item size is computed once from the first
/// child (measured at the calculated line slot) and every item is placed into
/// a slot of that size, with WinUI's `Fill` / `Uniform` stretch and per-line
/// justification.
#[derive(Clone, Copy, Debug)]
pub struct UniformGridLayout {
    /// `Orientation` (default [`LayoutOrientation::Horizontal`]: left to
    /// right, wrapping top to bottom). Reactive.
    pub orientation: Prop<LayoutOrientation>,
    /// `MinItemWidth` in DIPs (default `NaN`, meaning the first child's
    /// desired width). Negative finite values become `0`; other non-finite
    /// values mean automatic. Reactive.
    pub min_item_width: Prop<f32>,
    /// `MinItemHeight` in DIPs (default `NaN`, meaning the first child's
    /// desired height), sanitized like [`min_item_width`](Self::min_item_width).
    /// Reactive.
    pub min_item_height: Prop<f32>,
    /// Minimum spacing between rows in DIPs (default `0`). Reactive.
    pub min_row_spacing: Prop<f32>,
    /// Minimum spacing between columns in DIPs (default `0`). Reactive.
    pub min_column_spacing: Prop<f32>,
    /// Line justification along the minor axis (default `Start`). Reactive.
    pub items_justification: Prop<UniformGridLayoutItemsJustification>,
    /// Item stretch along the minor (and, for `Uniform`, major) axis
    /// (default `None`). Reactive.
    pub items_stretch: Prop<UniformGridLayoutItemsStretch>,
    /// `MaximumRowsOrColumns` (default `-1`, unlimited). Like WinUI, only the
    /// positive value limits items per line; `0` behaves as `1`, and other
    /// non-positive values behave as a very large limit. Reactive.
    pub maximum_rows_or_columns: Prop<i32>,
}

impl Default for UniformGridLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl UniformGridLayout {
    /// The WinUI defaults: horizontal flow, automatic item size, no spacing,
    /// start justification, no stretch, no line limit.
    pub fn new() -> Self {
        Self {
            orientation: Prop::from(LayoutOrientation::Horizontal),
            min_item_width: Prop::from(f32::NAN),
            min_item_height: Prop::from(f32::NAN),
            min_row_spacing: Prop::from(0.0_f32),
            min_column_spacing: Prop::from(0.0_f32),
            items_justification: Prop::from(UniformGridLayoutItemsJustification::Start),
            items_stretch: Prop::from(UniformGridLayoutItemsStretch::None),
            maximum_rows_or_columns: Prop::from(-1_i32),
        }
    }

    /// Sets `Orientation`. Reactive.
    pub fn orientation(mut self, orientation: impl Into<Prop<LayoutOrientation>>) -> Self {
        self.orientation = orientation.into();
        self
    }

    /// Sets `Orientation` to `Horizontal`.
    pub fn horizontal(self) -> Self {
        self.orientation(LayoutOrientation::Horizontal)
    }

    /// Sets `Orientation` to `Vertical`.
    pub fn vertical(self) -> Self {
        self.orientation(LayoutOrientation::Vertical)
    }

    /// Sets `MinItemWidth` in DIPs (`NaN` means automatic). Reactive.
    pub fn min_item_width(mut self, width: impl Into<Prop<f32>>) -> Self {
        self.min_item_width = width.into();
        self
    }

    /// Sets `MinItemHeight` in DIPs (`NaN` means automatic). Reactive.
    pub fn min_item_height(mut self, height: impl Into<Prop<f32>>) -> Self {
        self.min_item_height = height.into();
        self
    }

    /// Sets `MinRowSpacing` in DIPs. Reactive.
    pub fn min_row_spacing(mut self, spacing: impl Into<Prop<f32>>) -> Self {
        self.min_row_spacing = spacing.into();
        self
    }

    /// Sets `MinColumnSpacing` in DIPs. Reactive.
    pub fn min_column_spacing(mut self, spacing: impl Into<Prop<f32>>) -> Self {
        self.min_column_spacing = spacing.into();
        self
    }

    /// Sets `ItemsJustification`. Reactive.
    pub fn items_justification(
        mut self,
        justification: impl Into<Prop<UniformGridLayoutItemsJustification>>,
    ) -> Self {
        self.items_justification = justification.into();
        self
    }

    /// Sets `ItemsStretch`. Reactive.
    pub fn items_stretch(
        mut self,
        stretch: impl Into<Prop<UniformGridLayoutItemsStretch>>,
    ) -> Self {
        self.items_stretch = stretch.into();
        self
    }

    /// Sets `MaximumRowsOrColumns` (only positive values limit a line, like
    /// WinUI). Reactive.
    pub fn maximum_rows_or_columns(mut self, maximum: impl Into<Prop<i32>>) -> Self {
        self.maximum_rows_or_columns = maximum.into();
        self
    }
}

impl From<UniformGridLayout> for LayoutPanelLayout {
    fn from(layout: UniformGridLayout) -> Self {
        Self::new(layout)
    }
}

impl NonVirtualizingLayout for UniformGridLayout {
    fn measure(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        available_size: Size<f32>,
    ) -> Size<f32> {
        let spec = UniformGridSpec::from_layout(self);
        uniform_grid_measure(context, spec, available_size)
    }

    fn arrange(
        &self,
        context: &mut NonVirtualizingLayoutContext<'_>,
        final_size: Size<f32>,
    ) -> Size<f32> {
        let spec = UniformGridSpec::from_layout(self);
        let available_size = context.available_size();
        uniform_grid_arrange(context, spec, available_size, final_size)
    }
}

/// Settings of a [`fluent_layout_panel`].
///
/// Every property is reactive and follows signals, memos and appearance
/// changes. The default has no layout, no padding, border, corner radius or
/// background.
#[derive(Clone, Debug)]
pub struct LayoutPanelSettings {
    /// `Layout` (default `None`, WinUI's null layout: children are measured
    /// at the inner available size and all arranged in the full inner
    /// rectangle). Reactive.
    pub layout: Prop<Option<LayoutPanelLayout>>,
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

impl Default for LayoutPanelSettings {
    fn default() -> Self {
        Self {
            layout: Prop::from(None),
            padding: Prop::from(Edges::all(0.0_f32)),
            border_brush: None,
            border_thickness: Prop::from(Edges::all(0.0_f32)),
            corner_radius: Prop::from(Corners::all(0.0_f32)),
            background: None,
        }
    }
}

impl LayoutPanelSettings {
    /// The default settings: no layout, padding, border, corner radius or
    /// background.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `Layout`. Reactive.
    pub fn layout(mut self, layout: impl Into<LayoutPanelLayout>) -> Self {
        self.layout = Prop::from(Some(layout.into()));
        self
    }

    /// Sets a reactive `Layout` prop (`None` clears the layout). Reactive.
    pub fn layout_prop(mut self, layout: impl Into<Prop<Option<LayoutPanelLayout>>>) -> Self {
        self.layout = layout.into();
        self
    }

    /// Clears `Layout` (WinUI's null layout) without rebuilding the panel.
    pub fn clear_layout(mut self) -> Self {
        self.layout = Prop::from(None);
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

/// Forwards a child's own node so a layout listener can observe its frame
/// without replacing the child's element, styles, handlers or
/// [`nsh_core::element::ElementRef`].
struct LayoutTap<E>(E);

impl<E: Element> IntoElement for LayoutTap<E> {
    fn into_element(self) -> AnyElement {
        self.0.into_element()
    }
}

impl<E: Element> Element for LayoutTap<E> {
    fn node(&mut self) -> &mut ElNode {
        self.0.node()
    }
}

impl<E: Element> Interactive for LayoutTap<E> {}

/// One child of a [`fluent_layout_panel`].
struct LayoutPanelChild {
    element: AnyElement,
    offset_x: Signal<f32>,
    offset_y: Signal<f32>,
    observed: Signal<ChildObservation>,
    applied_mode: Rc<Cell<CellMode>>,
}

/// The child list of a [`fluent_layout_panel`].
///
/// Children are laid out in declaration order. The panel positions each
/// child in its own absolute cell; the child's own size and alignment still
/// decide how it fills or centers inside the slot the layout assigns.
#[derive(Default)]
pub struct LayoutPanelBuilder {
    children: Vec<LayoutPanelChild>,
}

impl LayoutPanelBuilder {
    /// An empty child list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a child after the previously added children.
    pub fn child<E>(mut self, child: E) -> Self
    where
        E: Element + Styled,
    {
        let offset_x = signal(0.0_f32);
        let offset_y = signal(0.0_f32);
        let applied_offset_x = Rc::new(Cell::new(0.0_f32));
        let applied_offset_y = Rc::new(Cell::new(0.0_f32));
        let observed = signal(ChildObservation::default());
        let applied_mode = Rc::new(Cell::new(CellMode::Hidden));
        let applied_x = applied_offset_x.clone();
        let applied_y = applied_offset_y.clone();
        let placed = child
            .relative()
            // The panel owns the child's position inside its cell. These
            // offsets reproduce WinUI's default `Stretch` alignment when a
            // child keeps an explicit size smaller than its slot (a child's
            // own `.self_center()` / `.self_end()` is preserved).
            .left(move || {
                let value = non_negative(offset_x.get());
                applied_x.set(value);
                px(value)
            })
            .top(move || {
                let value = non_negative(offset_y.get());
                applied_y.set(value);
                px(value)
            });
        let observed_watch = observed;
        let offset_x_watch = applied_offset_x.clone();
        let offset_y_watch = applied_offset_y.clone();
        // Listen on the child's own node instead of taking its `ElementRef`,
        // which the child (or its caller) may already have bound, and which
        // would replace the child's existing layout listeners.
        let placed = LayoutTap(placed).on_layout(move |frame_ref: &Bounds<Points>| {
            // The offsets that produced this frame, captured before setting
            // the signal can trigger an effect that changes them.
            let next = ChildObservation {
                frame: *frame_ref,
                offset_x: offset_x_watch.get(),
                offset_y: offset_y_watch.get(),
                reported: true,
            };
            if observed_watch.get_untracked() != next {
                observed_watch.set(next);
            }
        });
        self.children.push(LayoutPanelChild {
            element: placed.into_element(),
            offset_x,
            offset_y,
            observed,
            applied_mode,
        });
        self
    }
}

/// WinUI's `LayoutPanel`: hosts children through a [`NonVirtualizingLayout`]
/// and adds padding, border, corner radius and background.
///
/// `children` adds the children in declaration order through a
/// [`LayoutPanelBuilder`]. `LayoutPanel` has no focus, keyboard handling,
/// template or animation of its own: interactive children keep their own
/// behaviour, hit testing and accessibility. Changes to `layout`, padding,
/// border, radius and background apply immediately.
///
/// The panel's desired size is the layout's desired inner size plus padding
/// and border (with a null layout: the largest child desired size plus
/// padding and border). Child slots from the layout are offset by the left
/// and top padding and border, matching WinUI's `ArrangeOverride`. Content
/// outside the panel is clipped to the panel bounds.
pub fn fluent_layout_panel(
    settings: LayoutPanelSettings,
    children: impl FnOnce(LayoutPanelBuilder) -> LayoutPanelBuilder,
) -> impl Styled + Accessible {
    let LayoutPanelSettings {
        layout,
        padding,
        border_brush,
        border_thickness,
        corner_radius,
        background,
    } = settings;
    let entries = children(LayoutPanelBuilder::new()).children;
    let count = entries.len();

    let root_ref = element_ref();
    let frame = signal(Option::<Size<Points>>::None);
    let state = Rc::new(RefCell::new(LayoutState::default()));

    // The sizer dimensions the style bindings last applied, for the next
    // layout pass. The root watch snapshots them before any watch in the same
    // round can trigger an effect that applies new ones.
    let applied_sizer_width = Rc::new(Cell::new(0.0_f32));
    let applied_sizer_height = Rc::new(Cell::new(0.0_f32));
    let observed_sizer_width = Rc::new(Cell::new(0.0_f32));
    let observed_sizer_height = Rc::new(Cell::new(0.0_f32));

    let sizer_width = signal(0.0_f32);
    let sizer_height = signal(0.0_f32);

    let mut child_signals = Vec::with_capacity(count);
    for entry in &entries {
        child_signals.push(ChildSignals::new(
            entry.offset_x,
            entry.offset_y,
            entry.observed,
            entry.applied_mode.clone(),
        ));
    }
    let cell_refs: Vec<ElementRef> = (0..count).map(|_| element_ref()).collect();

    // Root watch: snapshots the sizer values used by the layout pass that
    // produced this root frame, and reports the root's outer slot.
    let snapshot_width = observed_sizer_width.clone();
    let snapshot_height = observed_sizer_height.clone();
    let applied_width_watch = applied_sizer_width.clone();
    let applied_height_watch = applied_sizer_height.clone();
    watch_measure(
        move || root_ref.node(),
        move |measurement: &Measurement, _root: Size<Points>| {
            snapshot_width.set(applied_width_watch.get());
            snapshot_height.set(applied_height_watch.get());
            let size = measurement.frame.size;
            let observed = Some(size);
            if frame.get_untracked() != observed {
                frame.set(observed);
            }
        },
    );

    for (index, signals) in child_signals.iter().enumerate() {
        let observed_cell = signals.observed_cell;
        let applied_mode_child = signals.applied_mode.clone();
        let cell_ref = cell_refs[index];
        watch_measure(
            move || cell_ref.node(),
            move |measurement: &Measurement, _root: Size<Points>| {
                // Publish every cell frame together with the mode that
                // produced it: a measurement cell's origin encodes its request
                // token, and an arranged cell's frame says which slot the
                // child frame currently belongs to.
                let next = CellObservation {
                    frame: measurement.frame,
                    mode: applied_mode_child.get(),
                };
                if observed_cell.get_untracked() != next {
                    observed_cell.set(next);
                }
            },
        );
    }

    let effect_frame = frame;
    let effect_observed_sizer_width = observed_sizer_width.clone();
    let effect_observed_sizer_height = observed_sizer_height.clone();
    let effect_state = state.clone();
    let effect_signals = child_signals.clone();
    let effect_layout = layout;
    let effect_padding = padding;
    let effect_border_thickness = border_thickness;
    effect(move || {
        // Subscribe to every observation and to the reactive settings before
        // any early return, so later rounds wake this effect.
        let observed_root = effect_frame.get();
        let applied_sizer = Size {
            width: effect_observed_sizer_width.get(),
            height: effect_observed_sizer_height.get(),
        };
        let padding_edges = effect_padding.get();
        let border_edges = effect_border_thickness.get();
        let layout_option = effect_layout.get();
        let cell_observations: Vec<CellObservation> = effect_signals
            .iter()
            .map(|signals| signals.observed_cell.get())
            .collect();
        let child_observations: Vec<ChildObservation> = effect_signals
            .iter()
            .map(|signals| signals.observed_child.get())
            .collect();
        let Some(observed_root) = observed_root.map(size_of_points) else {
            // The root has not been measured yet; wait for the root watch.
            return;
        };

        let padding_left = non_negative(padding_edges.left);
        let padding_right = non_negative(padding_edges.right);
        let padding_top = non_negative(padding_edges.top);
        let padding_bottom = non_negative(padding_edges.bottom);
        let border_left = non_negative(border_edges.left);
        let border_right = non_negative(border_edges.right);
        let border_top = non_negative(border_edges.top);
        let border_bottom = non_negative(border_edges.bottom);
        let horizontal_inset = padding_left + padding_right + border_left + border_right;
        let vertical_inset = padding_top + padding_bottom + border_top + border_bottom;

        {
            let mut state = effect_state.borrow_mut();
            if state.last_layout != layout_option {
                state.last_layout = layout_option.clone();
                state.cache = vec![Vec::new(); count];
                state.issued = vec![None; count];
                state.pending.clear();
                state.stale = vec![None; count];
            }
            if state.cache.len() != count {
                state.cache = vec![Vec::new(); count];
            }
            if state.issued.len() != count {
                state.issued = vec![None; count];
            }
            if state.stale.len() != count {
                state.stale = vec![None; count];
            }
            for cell in &cell_observations {
                let frame = cell.frame;
                if frame.origin.x.0 >= -(MEASURE_OFFSET * 0.5) {
                    continue;
                }
                let token = (border_left - MEASURE_OFFSET - frame.origin.x.0).round();
                if token < 1.0 || token > u32::MAX as f32 {
                    continue;
                }
                let token = token as u32;
                if let Some((index, constraint)) = state.pending.remove(&token)
                    && index < count
                {
                    let desired = Size {
                        width: non_negative(frame.size.width.0),
                        height: non_negative(frame.size.height.0),
                    };
                    upsert_desired(&mut state.cache[index], constraint, desired);
                }
            }
        }

        let (width_constrained, height_constrained) = {
            let mut state = effect_state.borrow_mut();
            if (observed_root.width - (applied_sizer.width + horizontal_inset)).abs()
                > LAYOUT_TOLERANCE
            {
                state.width_constrained = true;
            }
            if (observed_root.height - (applied_sizer.height + vertical_inset)).abs()
                > LAYOUT_TOLERANCE
            {
                state.height_constrained = true;
            }
            (state.width_constrained, state.height_constrained)
        };

        let final_inner = Size {
            width: non_negative(observed_root.width - horizontal_inset),
            height: non_negative(observed_root.height - vertical_inset),
        };
        let available = Size {
            width: if width_constrained {
                final_inner.width
            } else {
                f32::INFINITY
            },
            height: if height_constrained {
                final_inner.height
            } else {
                f32::INFINITY
            },
        };

        let mut primary = run_layout_pass_from(
            &effect_state,
            layout_option.as_ref(),
            count,
            available,
            Some(final_inner),
        );
        if !primary.missing.is_empty() {
            issue_missing(&primary.missing, &effect_state, &effect_signals, count);
            return;
        }
        if invalidate_stale_children(
            &effect_state,
            count,
            &primary,
            &cell_observations,
            &child_observations,
        ) {
            primary = run_layout_pass_from(
                &effect_state,
                layout_option.as_ref(),
                count,
                available,
                Some(final_inner),
            );
            if !primary.missing.is_empty() {
                issue_missing(&primary.missing, &effect_state, &effect_signals, count);
                return;
            }
        }

        let natural_width = if width_constrained {
            let pass = {
                let state = effect_state.borrow();
                run_layout_pass(
                    layout_option.as_ref(),
                    count,
                    &state.cache,
                    Size {
                        width: f32::INFINITY,
                        height: available.height,
                    },
                    None,
                )
            };
            if !pass.missing.is_empty() {
                issue_missing(&pass.missing, &effect_state, &effect_signals, count);
                return;
            }
            Some(pass.measure_size)
        } else {
            None
        };

        let natural_height = if height_constrained {
            let pass = {
                let state = effect_state.borrow();
                run_layout_pass(
                    layout_option.as_ref(),
                    count,
                    &state.cache,
                    Size {
                        width: available.width,
                        height: f32::INFINITY,
                    },
                    None,
                )
            };
            if !pass.missing.is_empty() {
                issue_missing(&pass.missing, &effect_state, &effect_signals, count);
                return;
            }
            Some(pass.measure_size)
        } else {
            None
        };

        let reported_width = if width_constrained {
            natural_width
                .map(|size| size.width)
                .unwrap_or(primary.measure_size.width)
        } else {
            primary.measure_size.width
        };
        let reported_height = if height_constrained {
            natural_height
                .map(|size| size.height)
                .unwrap_or(primary.measure_size.height)
        } else {
            primary.measure_size.height
        };

        let reported_width = non_negative(reported_width);
        let reported_height = non_negative(reported_height);
        set_signal(sizer_width, reported_width);
        set_signal(sizer_height, reported_height);

        {
            let mut state = effect_state.borrow_mut();
            state.issued.fill(None);
        }

        let snap = |value: f32| round_to_nearest_pixel(px(value)).0;
        for (index, signals) in effect_signals.iter().enumerate() {
            let slot = primary.slots.get(index).copied().flatten();
            if let Some(slot) = slot {
                let slot = sanitize_slot(slot);
                let observation = child_observations[index];
                let cell = cell_observations[index];
                let ink_width = non_negative(observation.frame.size.width.0);
                let ink_height = non_negative(observation.frame.size.height.0);
                let arranged = matches!(
                    cell.mode,
                    CellMode::Arrange(cell_slot) if slot_matches(cell_slot, slot)
                );
                let (offset_x, offset_y) = if observation.reported && arranged {
                    let css_origin_x = observation.frame.origin.x.0 - observation.offset_x;
                    let css_origin_y = observation.frame.origin.y.0 - observation.offset_y;
                    let offset_x = if css_origin_x.abs() <= START_EPSILON {
                        centered_offset(slot.width, ink_width)
                    } else {
                        0.0
                    };
                    let offset_y = if css_origin_y.abs() <= START_EPSILON {
                        centered_offset(slot.height, ink_height)
                    } else {
                        0.0
                    };
                    (offset_x, offset_y)
                } else {
                    (
                        signals.offset_x.get_untracked(),
                        signals.offset_y.get_untracked(),
                    )
                };
                let mode = CellMode::Arrange(slot);
                set_signal(signals.mode, mode);
                set_signal(signals.cell_left, snap(padding_left + slot.x));
                set_signal(signals.cell_top, snap(padding_top + slot.y));
                set_signal(signals.cell_width, CellWidth::Px(non_negative(slot.width)));
                set_signal(
                    signals.cell_height,
                    CellHeight::Px(non_negative(slot.height)),
                );
                set_signal(signals.cell_max_width, None);
                set_signal(signals.cell_max_height, None);
                set_signal(signals.cell_shown, true);
                set_signal(signals.offset_x, offset_x);
                set_signal(signals.offset_y, offset_y);
            } else {
                set_signal(signals.mode, CellMode::Hidden);
                set_signal(signals.cell_left, 0.0);
                set_signal(signals.cell_top, 0.0);
                set_signal(signals.cell_width, CellWidth::Px(0.0));
                set_signal(signals.cell_height, CellHeight::Px(0.0));
                set_signal(signals.cell_max_width, None);
                set_signal(signals.cell_max_height, None);
                set_signal(signals.cell_shown, false);
                set_signal(signals.offset_x, 0.0);
                set_signal(signals.offset_y, 0.0);
            }
        }
    });

    // In-flow sizer: reports the layout's desired inner size so the panel
    // takes desired size plus padding and border when auto-sized, while a
    // constrained axis keeps the slot the parent or the caller gave the root.
    // Hidden: laid out, not painted, hit or announced.
    let applied_width_style = applied_sizer_width.clone();
    let applied_height_style = applied_sizer_height.clone();
    let sizer = view()
        .flex_none()
        .w(move || {
            let value = non_negative(sizer_width.get());
            applied_width_style.set(value);
            px(value)
        })
        .h(move || {
            let value = non_negative(sizer_height.get());
            applied_height_style.set(value);
            px(value)
        })
        .opacity(0.0)
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true);

    // Out-of-flow cells: one absolute, clipped grid cell per child. The cell
    // is either offscreen at `max-content × auto` for a child measurement,
    // or at the arranged slot. The child sits in a single `1fr × 1fr` track
    // so an auto-sized child stretches to the slot and a sized child starts
    // at the slot's top-left; the watched child frame then reproduces
    // WinUI's centered `Stretch` offset.
    let mut cells = Vec::with_capacity(count);
    for (index, entry) in entries.into_iter().enumerate() {
        let signals = child_signals[index].clone();
        let cell_ref = cell_refs[index];
        let applied_mode_style = signals.applied_mode.clone();
        let column_signals = signals.clone();
        let row_signals = signals.clone();
        let cell = view()
            .absolute()
            .element_ref(&cell_ref)
            .left(move || px(signals.cell_left.get()))
            .top(move || px(signals.cell_top.get()))
            .grid()
            .grid_template_columns(move || {
                if matches!(column_signals.mode.get(), CellMode::Arrange(_)) {
                    "1fr"
                } else {
                    "none"
                }
            })
            .grid_template_rows(move || {
                if matches!(row_signals.mode.get(), CellMode::Arrange(_)) {
                    "1fr"
                } else {
                    "none"
                }
            })
            .overflow_hidden()
            .state_inline_style(move || {
                applied_mode_style.set(signals.mode.get());
                cell_inline_style(&signals)
            })
            .child(entry.element);
        cells.push(cell.into_element());
    }

    let mut root = view()
        .relative()
        .flex_none()
        .overflow_hidden()
        .element_ref(&root_ref)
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
        .rounded_bl(move || px(non_negative(corner_radius.get().bottom_left)))
        .child(sizer)
        .children(cells);
    if let Some(brush) = border_brush {
        root = root.border_color(move || brush.get());
    } else {
        // WinUI paints nothing for a null BorderBrush; NSH's default border
        // colour is opaque, so reserve border widths with a clear brush.
        root = root.border_color(AdaptiveColor::TRANSPARENT);
    }
    if let Some(background) = background {
        root = root.bg(move || background.get());
    }
    root
}

/// The states of one child's cell and its watched observations.
#[derive(Clone)]
struct ChildSignals {
    observed_cell: Signal<CellObservation>,
    observed_child: Signal<ChildObservation>,
    mode: Signal<CellMode>,
    cell_left: Signal<f32>,
    cell_top: Signal<f32>,
    cell_width: Signal<CellWidth>,
    cell_height: Signal<CellHeight>,
    cell_max_width: Signal<Option<f32>>,
    cell_max_height: Signal<Option<f32>>,
    cell_shown: Signal<bool>,
    offset_x: Signal<f32>,
    offset_y: Signal<f32>,
    applied_mode: Rc<Cell<CellMode>>,
}

impl ChildSignals {
    fn new(
        offset_x: Signal<f32>,
        offset_y: Signal<f32>,
        observed_child: Signal<ChildObservation>,
        applied_mode: Rc<Cell<CellMode>>,
    ) -> Self {
        Self {
            observed_cell: signal(CellObservation::default()),
            observed_child,
            mode: signal(CellMode::Hidden),
            cell_left: signal(0.0_f32),
            cell_top: signal(0.0_f32),
            cell_width: signal(CellWidth::Px(0.0)),
            cell_height: signal(CellHeight::Px(0.0)),
            cell_max_width: signal(None),
            cell_max_height: signal(None),
            cell_shown: signal(false),
            offset_x,
            offset_y,
            applied_mode,
        }
    }
}

/// A cell's placement mode. It is stored in signals so watches can name the
/// mode that produced an observed frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum CellMode {
    #[default]
    Hidden,
    Measure(MeasureConstraint),
    Arrange(SlotRect),
}

/// A child's arranged slot in the layout's inner coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct SlotRect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

/// The last frame a child's own node reported inside its cell, together with
/// the panel offsets that produced it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ChildObservation {
    frame: Bounds<Points>,
    offset_x: f32,
    offset_y: f32,
    reported: bool,
}

/// The last frame a child's cell reported, together with the mode that
/// produced it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct CellObservation {
    frame: Bounds<Points>,
    mode: CellMode,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum CellWidth {
    Px(f32),
    MaxContent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum CellHeight {
    Px(f32),
    Auto,
}

/// An arranged child observation that disagreed with the layout's slot and
/// the child's cached desired size. Remembering it keeps a permanently
/// overflowing or constrained child from re-measuring in a loop.
#[derive(Clone, Copy, Debug, PartialEq)]
struct StaleChild {
    slot: SlotRect,
    frame: Size<f32>,
    desired: Size<f32>,
}

impl StaleChild {
    fn matches(&self, other: &Self) -> bool {
        let close = |a: f32, b: f32| (a - b).abs() <= LAYOUT_TOLERANCE;
        close(self.slot.x, other.slot.x)
            && close(self.slot.y, other.slot.y)
            && close(self.slot.width, other.slot.width)
            && close(self.slot.height, other.slot.height)
            && close(self.frame.width, other.frame.width)
            && close(self.frame.height, other.frame.height)
            && close(self.desired.width, other.desired.width)
            && close(self.desired.height, other.desired.height)
    }
}

/// Tracks constraint heuristics, the per-child measurement cache and the
/// pending measurement cell currently requested for each child.
#[derive(Default)]
struct LayoutState {
    width_constrained: bool,
    height_constrained: bool,
    last_layout: Option<LayoutPanelLayout>,
    cache: Vec<Vec<(MeasureConstraint, Size<f32>)>>,
    issued: Vec<Option<MeasureConstraint>>,
    pending: HashMap<u32, (usize, MeasureConstraint)>,
    token: u32,
    stale: Vec<Option<StaleChild>>,
}

/// One layout pass's outcome.
struct PassOutcome {
    measure_size: Size<f32>,
    slots: Vec<Option<Bounds<f32>>>,
    missing: Vec<(usize, MeasureConstraint)>,
    /// The desired size the layout measured for each child in this pass, when
    /// the layout requested a measurement for it.
    desired: Vec<Option<Size<f32>>>,
}

fn run_layout_pass(
    layout: Option<&LayoutPanelLayout>,
    child_count: usize,
    cache: &[Vec<(MeasureConstraint, Size<f32>)>],
    available: Size<f32>,
    final_size: Option<Size<f32>>,
) -> PassOutcome {
    let available = sanitize_available_size(available);
    let mut context = NonVirtualizingLayoutContext::new(child_count, available, cache);
    let measure_size = if let Some(layout) = layout {
        sanitize_size(layout.0.measure(&mut context, available))
    } else {
        let mut desired = Size::new(0.0_f32, 0.0_f32);
        for index in 0..child_count {
            let child = context.measure_child(index, available);
            desired.width = desired.width.max(child.width);
            desired.height = desired.height.max(child.height);
        }
        sanitize_size(desired)
    };

    if !context.missing.is_empty() {
        return PassOutcome {
            measure_size,
            slots: vec![None; child_count],
            missing: std::mem::take(&mut context.missing),
            desired: Vec::new(),
        };
    }

    if let Some(final_size) = final_size {
        if let Some(layout) = layout {
            let _ = sanitize_size(layout.0.arrange(&mut context, final_size));
        } else {
            for index in 0..child_count {
                context.arrange_child(index, Bounds::new(Point::new(0.0, 0.0), final_size));
            }
        }
        let desired = (0..child_count)
            .map(|index| context.measured_desired(index))
            .collect();
        let slots = if context.missing.is_empty() {
            std::mem::take(&mut context.slots)
        } else {
            vec![None; child_count]
        };
        PassOutcome {
            measure_size,
            slots,
            missing: std::mem::take(&mut context.missing),
            desired,
        }
    } else {
        PassOutcome {
            measure_size,
            slots: vec![None; child_count],
            missing: std::mem::take(&mut context.missing),
            desired: Vec::new(),
        }
    }
}

fn run_layout_pass_from(
    state: &Rc<RefCell<LayoutState>>,
    layout: Option<&LayoutPanelLayout>,
    child_count: usize,
    available: Size<f32>,
    final_size: Option<Size<f32>>,
) -> PassOutcome {
    let state = state.borrow();
    run_layout_pass(layout, child_count, &state.cache, available, final_size)
}

fn slot_matches(a: SlotRect, b: SlotRect) -> bool {
    let close = |left: f32, right: f32| (left - right).abs() <= LAYOUT_TOLERANCE;
    close(a.x, b.x) && close(a.y, b.y) && close(a.width, b.width) && close(a.height, b.height)
}

/// A child's arranged frame should either fill its slot (an auto-sized child
/// stretched to the slot) or match the desired size the layout measured for it
/// (an explicit-size child smaller or larger than its slot). When it matches
/// neither, the child changed its own size after the cached measurement and
/// the layout needs a fresh measurement.
fn stale_child(slot: SlotRect, frame: Size<f32>, desired: Size<f32>) -> Option<StaleChild> {
    let stale_axis = |frame: f32, slot: f32, desired: f32| {
        (frame - slot).abs() > LAYOUT_TOLERANCE && (frame - desired).abs() > LAYOUT_TOLERANCE
    };
    if stale_axis(frame.width, slot.width, desired.width)
        || stale_axis(frame.height, slot.height, desired.height)
    {
        Some(StaleChild {
            slot,
            frame,
            desired,
        })
    } else {
        None
    }
}

/// Clears the measurement cache of children whose arranged frame shows a size
/// change since the layout measured them. Returns whether any child was
/// invalidated so the caller can re-run the layout and request measurements.
fn invalidate_stale_children(
    state: &Rc<RefCell<LayoutState>>,
    count: usize,
    primary: &PassOutcome,
    cell_observations: &[CellObservation],
    child_observations: &[ChildObservation],
) -> bool {
    let mut state = state.borrow_mut();
    let mut invalidated = false;
    for index in 0..count {
        let Some(slot) = primary.slots.get(index).copied().flatten() else {
            if let Some(stale) = state.stale.get_mut(index) {
                *stale = None;
            }
            continue;
        };
        let slot = sanitize_slot(slot);
        let Some(desired) = primary.desired.get(index).copied().flatten() else {
            continue;
        };
        let observation = child_observations.get(index).copied().unwrap_or_default();
        let cell = cell_observations.get(index).copied().unwrap_or_default();
        let CellMode::Arrange(cell_slot) = cell.mode else {
            continue;
        };
        if !observation.reported || !slot_matches(cell_slot, slot) {
            continue;
        }
        let frame = Size {
            width: non_negative(observation.frame.size.width.0),
            height: non_negative(observation.frame.size.height.0),
        };
        match stale_child(slot, frame, desired) {
            Some(stale) => {
                if state.stale[index].is_some_and(|previous| previous.matches(&stale)) {
                    continue;
                }
                state.cache[index].clear();
                state.issued[index] = None;
                state.pending.retain(|_, (child, _)| *child != index);
                state.stale[index] = Some(stale);
                invalidated = true;
            }
            None => {
                state.stale[index] = None;
            }
        }
    }
    invalidated
}

/// Schedules one missing measurement per child. A child already waiting for
/// a constraint that is still missing keeps its current measuring cell so an
/// in-flight observation is not discarded.
fn issue_missing(
    missing: &[(usize, MeasureConstraint)],
    state: &Rc<RefCell<LayoutState>>,
    signals: &[ChildSignals],
    child_count: usize,
) {
    let mut per_child: Vec<Vec<MeasureConstraint>> = vec![Vec::new(); child_count];
    for &(index, constraint) in missing {
        if index < child_count && !per_child[index].contains(&constraint) {
            per_child[index].push(constraint);
        }
    }
    let mut pending = Vec::new();
    {
        let mut state = state.borrow_mut();
        for (index, constraints) in per_child.iter().enumerate() {
            if constraints.is_empty() {
                continue;
            }
            if let Some(issued) = state.issued[index]
                && constraints.contains(&issued)
            {
                continue;
            }
            let constraint = constraints[0];
            state.issued[index] = Some(constraint);
            state.token = state.token.wrapping_add(1);
            let token = state.token;
            state.pending.insert(token, (index, constraint));
            pending.push((index, constraint, token));
        }
    }
    for (index, constraint, token) in pending {
        let signals = &signals[index];
        set_signal(signals.mode, CellMode::Measure(constraint));
        set_signal(signals.cell_left, -(MEASURE_OFFSET + token as f32));
        set_signal(signals.cell_top, 0.0);
        set_signal(signals.cell_width, CellWidth::MaxContent);
        set_signal(signals.cell_height, CellHeight::Auto);
        set_signal(signals.cell_max_width, constraint.width);
        set_signal(signals.cell_max_height, constraint.height);
        set_signal(signals.cell_shown, true);
        set_signal(signals.offset_x, 0.0);
        set_signal(signals.offset_y, 0.0);
    }
}

fn size_of_points(size: Size<Points>) -> Size<f32> {
    Size {
        width: size.width.0,
        height: size.height.0,
    }
}

fn lookup_desired(
    entries: &[(MeasureConstraint, Size<f32>)],
    constraint: MeasureConstraint,
) -> Option<Size<f32>> {
    entries
        .iter()
        .find_map(|(candidate, desired)| (*candidate == constraint).then_some(*desired))
}

fn fallback_desired(entries: &[(MeasureConstraint, Size<f32>)]) -> Size<f32> {
    entries
        .last()
        .map(|(_, desired)| *desired)
        .unwrap_or(Size::new(0.0, 0.0))
}

fn upsert_desired(
    entries: &mut Vec<(MeasureConstraint, Size<f32>)>,
    constraint: MeasureConstraint,
    desired: Size<f32>,
) {
    if let Some(entry) = entries.iter_mut().find(|(c, _)| *c == constraint) {
        entry.1 = desired;
    } else {
        entries.push((constraint, desired));
    }
}

/// Inline style of a child cell: shown/hidden plus the cell's box. `Width`,
/// `Height`, `MaxWidth` and `MaxHeight` are written every time so a signal
/// change replaces the previous value; `Null` resets a maximum to CSS `none`.
fn cell_inline_style(signals: &ChildSignals) -> Style {
    let mut style = Style::default();
    let display = if !signals.cell_shown.get() {
        "none"
    } else if matches!(signals.mode.get(), CellMode::Arrange(_)) {
        "grid"
    } else {
        // Measuring cells use a plain block box: a fixed `1fr` grid track
        // collapses to zero when both `MaxWidth` and `MaxHeight` cap an
        // auto-sized cell, whereas a block box honors both caps.
        "block"
    };
    style = style.with(
        StyleKey::Display,
        StyleKey::Display
            .parse_value(StyleValue::Str(display))
            .unwrap_or(PropertyValue::Default),
    );
    let width = match signals.cell_width.get() {
        CellWidth::Px(value) => StyleValue::Number(non_negative(value)),
        CellWidth::MaxContent => StyleValue::Str("max-content"),
    };
    style = style.with(
        StyleKey::Width,
        StyleKey::Width
            .parse_value(width)
            .unwrap_or(PropertyValue::Default),
    );
    let height = match signals.cell_height.get() {
        CellHeight::Px(value) => StyleValue::Number(non_negative(value)),
        CellHeight::Auto => StyleValue::Str("auto"),
    };
    style = style.with(
        StyleKey::Height,
        StyleKey::Height
            .parse_value(height)
            .unwrap_or(PropertyValue::Default),
    );
    let max_width = match signals.cell_max_width.get() {
        Some(value) => StyleValue::Number(non_negative(value)),
        None => StyleValue::Null,
    };
    style = style.with(
        StyleKey::MaxWidth,
        StyleKey::MaxWidth
            .parse_value(max_width)
            .unwrap_or(PropertyValue::Default),
    );
    let max_height = match signals.cell_max_height.get() {
        Some(value) => StyleValue::Number(non_negative(value)),
        None => StyleValue::Null,
    };
    style = style.with(
        StyleKey::MaxHeight,
        StyleKey::MaxHeight
            .parse_value(max_height)
            .unwrap_or(PropertyValue::Default),
    );
    style
}

fn set_signal<T: Clone + PartialEq + 'static>(signal: Signal<T>, value: T) {
    if signal.get_untracked() != value {
        signal.set(value);
    }
}

/// Finite non-negative length; invalid or negative values rest at `0`.
fn non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Finite length; invalid values rest at `0`. Negative values are kept.
fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// Finite spacing; invalid values rest at `0`.
fn spacing_value(value: f32) -> f32 {
    finite_or_zero(value)
}

/// Available length: finite negatives rest at `0`; non-finite values are
/// unbounded.
fn sanitize_available(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        f32::INFINITY
    }
}

fn sanitize_available_size(size: Size<f32>) -> Size<f32> {
    Size {
        width: sanitize_available(size.width),
        height: sanitize_available(size.height),
    }
}

fn sanitize_size(size: Size<f32>) -> Size<f32> {
    Size {
        width: non_negative(size.width),
        height: non_negative(size.height),
    }
}

fn finite_constraint(value: f32) -> Option<f32> {
    if value.is_finite() {
        Some(value.max(0.0))
    } else {
        None
    }
}

fn sanitize_bounds(bounds: Bounds<f32>) -> Bounds<f32> {
    Bounds::new(
        Point::new(
            finite_or_zero(bounds.origin.x),
            finite_or_zero(bounds.origin.y),
        ),
        Size::new(
            non_negative(bounds.size.width),
            non_negative(bounds.size.height),
        ),
    )
}

fn sanitize_slot(bounds: Bounds<f32>) -> SlotRect {
    let bounds = sanitize_bounds(bounds);
    SlotRect {
        x: bounds.origin.x,
        y: bounds.origin.y,
        width: bounds.size.width,
        height: bounds.size.height,
    }
}

/// Centered alignment offset of an ink size inside a cell, snapped to device
/// pixels so fractional cell origins do not feed rounding back into the
/// observed ink size; negative offsets (ink larger than cell) become 0.
fn centered_offset(cell: f32, ink: f32) -> f32 {
    let offset = (cell - ink) / 2.0;
    if offset > 0.0 {
        round_to_nearest_pixel(px(offset)).0
    } else {
        0.0
    }
}

// ---------------------------------------------------------------------------
// Shared flow-layout helpers and built-in layouts.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ScrollOrientation {
    Vertical,
    Horizontal,
}

/// Bounds in flow coordinates: `minor` is the cross axis, `major` the flow
/// axis. Vertical scroll maps minor to X/width and major to Y/height;
/// horizontal scroll maps minor to Y/height and major to X/width.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FlowRect {
    minor_start: f32,
    major_start: f32,
    minor_size: f32,
    major_size: f32,
}

fn flow_minor(size: Size<f32>, orientation: ScrollOrientation) -> f32 {
    match orientation {
        ScrollOrientation::Vertical => size.width,
        ScrollOrientation::Horizontal => size.height,
    }
}

fn flow_major(size: Size<f32>, orientation: ScrollOrientation) -> f32 {
    match orientation {
        ScrollOrientation::Vertical => size.height,
        ScrollOrientation::Horizontal => size.width,
    }
}

fn flow_size(minor_size: f32, major_size: f32, orientation: ScrollOrientation) -> Size<f32> {
    match orientation {
        ScrollOrientation::Vertical => Size::new(minor_size, major_size),
        ScrollOrientation::Horizontal => Size::new(major_size, minor_size),
    }
}

fn flow_to_bounds(rect: FlowRect, orientation: ScrollOrientation) -> Bounds<f32> {
    match orientation {
        ScrollOrientation::Vertical => Bounds::new(
            Point::new(rect.minor_start, rect.major_start),
            Size::new(rect.minor_size, rect.major_size),
        ),
        ScrollOrientation::Horizontal => Bounds::new(
            Point::new(rect.major_start, rect.minor_start),
            Size::new(rect.major_size, rect.minor_size),
        ),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineAlignment {
    Start,
    Center,
    End,
    SpaceAround,
    SpaceBetween,
    SpaceEvenly,
}

#[allow(clippy::too_many_arguments)]
fn perform_line_alignment(
    rects: &mut [FlowRect],
    line_start: usize,
    count: usize,
    space_at_line_start: f32,
    space_at_line_end: f32,
    line_size: f32,
    alignment: LineAlignment,
    is_wrapping: bool,
    final_minor: f32,
    scroll_same_as_flow: bool,
) {
    let total_space = space_at_line_start + space_at_line_end;
    for relative in 0..count {
        let rect = &mut rects[line_start + relative];
        rect.major_size = line_size;
        if !scroll_same_as_flow && (space_at_line_start != 0.0 || space_at_line_end != 0.0) {
            match alignment {
                LineAlignment::Start => {
                    rect.minor_start -= space_at_line_start;
                }
                LineAlignment::End => {
                    rect.minor_start += space_at_line_end;
                }
                LineAlignment::Center => {
                    rect.minor_start -= space_at_line_start;
                    rect.minor_start += total_space / 2.0;
                }
                LineAlignment::SpaceAround => {
                    let inter_item_space = if count >= 1 {
                        total_space / (count as f32 * 2.0)
                    } else {
                        0.0
                    };
                    rect.minor_start -= space_at_line_start;
                    rect.minor_start += inter_item_space * (((relative + 1) * 2 - 1) as f32);
                }
                LineAlignment::SpaceBetween => {
                    let inter_item_space = if count > 1 {
                        total_space / (count - 1) as f32
                    } else {
                        0.0
                    };
                    rect.minor_start -= space_at_line_start;
                    rect.minor_start += inter_item_space * relative as f32;
                }
                LineAlignment::SpaceEvenly => {
                    let inter_item_space = if count >= 1 {
                        total_space / (count + 1) as f32
                    } else {
                        0.0
                    };
                    rect.minor_start -= space_at_line_start;
                    rect.minor_start += inter_item_space * (relative + 1) as f32;
                }
            }
        }
        // The flow's last-extent origin is always (0, 0) for a
        // non-virtualizing layout, so no origin subtraction is needed here.
        if !is_wrapping {
            rect.minor_size = rect.minor_size.max(final_minor);
        }
    }
}

/// WinUI's `FlowLayoutAlgorithm::ArrangeVirtualizingLayout` followed by
/// `Element.Arrange`, returning `max(finalSize, lastExtent)` like
/// `FlowLayoutAlgorithm::Arrange`.
#[allow(clippy::too_many_arguments)]
fn flow_arrange(
    context: &mut NonVirtualizingLayoutContext<'_>,
    mut rects: Vec<FlowRect>,
    scroll: ScrollOrientation,
    available_size: Size<f32>,
    final_size: Size<f32>,
    alignment: LineAlignment,
    is_wrapping: bool,
    last_extent: Size<f32>,
) -> Size<f32> {
    let count = rects.len();
    let final_minor = flow_minor(final_size, scroll);
    let scroll_same_as_flow = flow_minor(available_size, scroll) == f32::INFINITY;

    if count > 0 {
        let mut count_in_line = 1_usize;
        let mut previous = rects[0];
        let mut current_line_offset = previous.major_start;
        let mut space_at_line_start = previous.minor_start;
        let mut current_line_size = previous.major_size;

        for index in 1..count {
            let current = rects[index];
            if current.major_start != current_line_offset {
                let space_at_line_end = final_minor - previous.minor_start - previous.minor_size;
                perform_line_alignment(
                    &mut rects,
                    index - count_in_line,
                    count_in_line,
                    space_at_line_start,
                    space_at_line_end,
                    current_line_size,
                    alignment,
                    is_wrapping,
                    final_minor,
                    scroll_same_as_flow,
                );
                space_at_line_start = current.minor_start;
                count_in_line = 0;
                current_line_offset = current.major_start;
                current_line_size = 0.0;
            }
            count_in_line += 1;
            current_line_size = current_line_size.max(current.major_size);
            previous = current;
        }

        if count_in_line > 0 {
            let space_at_line_end = final_minor - previous.minor_start - previous.minor_size;
            perform_line_alignment(
                &mut rects,
                count - count_in_line,
                count_in_line,
                space_at_line_start,
                space_at_line_end,
                current_line_size,
                alignment,
                is_wrapping,
                final_minor,
                scroll_same_as_flow,
            );
        }
    }

    for (index, rect) in rects.iter().enumerate() {
        context.arrange_child(index, flow_to_bounds(*rect, scroll));
    }

    let last_extent = sanitize_size(last_extent);
    Size {
        width: final_size.width.max(last_extent.width),
        height: final_size.height.max(last_extent.height),
    }
}

// ---------------------------------------------------------------------------
// StackLayout
// ---------------------------------------------------------------------------

fn stack_scroll_orientation(orientation: LayoutOrientation) -> ScrollOrientation {
    match orientation {
        LayoutOrientation::Vertical => ScrollOrientation::Vertical,
        LayoutOrientation::Horizontal => ScrollOrientation::Horizontal,
    }
}

/// The measured extent WinUI's `StackLayout::GetExtent` computes from the
/// desired sizes. The 100-slot estimation buffer, the regular/irregular
/// rounding and the `max(0, count * (average + spacing) - spacing)` formula
/// reproduce `StackLayoutState` and `StackLayout` for one consistent pass.
fn stack_layout_extent(
    desireds: &[Size<f32>],
    scroll: ScrollOrientation,
    spacing: f32,
) -> Size<f32> {
    const BUFFER_SIZE: usize = 100;
    let mut buffer = [-1.0_f64; BUFFER_SIZE];
    let mut total_element_size = 0.0_f64;
    let mut total_elements_measured = 0_usize;
    let mut last_element_size = 0.0_f64;
    let mut regular = true;
    let mut max_arrange_bounds = 0.0_f32;

    for (index, desired) in desireds.iter().enumerate() {
        let major_size = flow_major(*desired, scroll) as f64;
        let minor_size = flow_minor(*desired, scroll);
        let slot = index % BUFFER_SIZE;
        let buffered = buffer[slot];
        let already_measured = buffered != -1.0;
        let previous_last = last_element_size;
        if !already_measured {
            total_elements_measured += 1;
        }
        total_element_size -= if already_measured { buffered } else { 0.0 };
        total_element_size += major_size;
        last_element_size = major_size;
        buffer[slot] = major_size;
        if regular && previous_last != 0.0 && previous_last != last_element_size {
            regular = false;
        }
        max_arrange_bounds = max_arrange_bounds.max(minor_size);
    }

    let items_count = desireds.len() as f64;
    let average = if total_elements_measured == 0 {
        0.0
    } else {
        let average = total_element_size / total_elements_measured as f64;
        if regular { average } else { average.round() }
    };
    let spacing = spacing as f64;
    let major_extent = (items_count * (average + spacing) - spacing).max(0.0) as f32;
    flow_size(minor_size_value(max_arrange_bounds), major_extent, scroll)
}

fn minor_size_value(value: f32) -> f32 {
    non_negative(value)
}

fn stack_layout_measure(
    context: &mut NonVirtualizingLayoutContext<'_>,
    scroll: ScrollOrientation,
    spacing: f32,
    available_size: Size<f32>,
) -> Size<f32> {
    let available_size = sanitize_available_size(available_size);
    let count = context.children_count();
    let mut desireds = Vec::with_capacity(count);
    for index in 0..count {
        let desired = context.measure_child(index, available_size);
        desireds.push(sanitize_size(desired));
    }
    stack_layout_extent(&desireds, scroll, spacing)
}

fn stack_layout_arrange(
    context: &mut NonVirtualizingLayoutContext<'_>,
    scroll: ScrollOrientation,
    spacing: f32,
    available_size: Size<f32>,
    final_size: Size<f32>,
) -> Size<f32> {
    let available_size = sanitize_available_size(available_size);
    let count = context.children_count();
    let mut desireds = Vec::with_capacity(count);
    for index in 0..count {
        desireds.push(sanitize_size(context.desired_size(index)));
    }
    let mut rects = Vec::with_capacity(count);
    let mut major_start = 0.0_f32;
    for desired in &desireds {
        let minor_size = flow_minor(*desired, scroll);
        let major_size = flow_major(*desired, scroll);
        rects.push(FlowRect {
            minor_start: 0.0,
            major_start,
            minor_size,
            major_size,
        });
        major_start = major_start + major_size + spacing;
    }
    let extent = stack_layout_extent(&desireds, scroll, spacing);
    flow_arrange(
        context,
        rects,
        scroll,
        available_size,
        final_size,
        LineAlignment::Start,
        false,
        extent,
    )
}

// ---------------------------------------------------------------------------
// UniformGridLayout
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct UniformGridSpec {
    orientation: LayoutOrientation,
    min_item_width: f32,
    min_item_height: f32,
    min_row_spacing: f32,
    min_column_spacing: f32,
    justification: UniformGridLayoutItemsJustification,
    stretch: UniformGridLayoutItemsStretch,
    maximum_rows_or_columns: i32,
}

impl UniformGridSpec {
    fn from_layout(layout: &UniformGridLayout) -> Self {
        Self {
            orientation: layout.orientation.get(),
            min_item_width: auto_or_length(layout.min_item_width.get()),
            min_item_height: auto_or_length(layout.min_item_height.get()),
            min_row_spacing: spacing_value(layout.min_row_spacing.get()),
            min_column_spacing: spacing_value(layout.min_column_spacing.get()),
            justification: layout.items_justification.get(),
            stretch: layout.items_stretch.get(),
            maximum_rows_or_columns: layout.maximum_rows_or_columns.get(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct EffectiveItemSize {
    width: f64,
    height: f64,
}

fn uniform_scroll_orientation(orientation: LayoutOrientation) -> ScrollOrientation {
    match orientation {
        LayoutOrientation::Horizontal => ScrollOrientation::Vertical,
        LayoutOrientation::Vertical => ScrollOrientation::Horizontal,
    }
}

/// `MinItemWidth` / `MinItemHeight` as WinUI interprets them: `NaN` is
/// automatic (first child's desired size); a finite value is fixed and
/// clamped to at least zero; other non-finite values behave as automatic.
fn auto_or_length(value: f32) -> f32 {
    if value.is_nan() {
        f32::NAN
    } else if value.is_finite() {
        value.max(0.0)
    } else {
        f32::NAN
    }
}

fn uniform_min_item_spacing(spec: UniformGridSpec) -> f32 {
    match spec.orientation {
        LayoutOrientation::Horizontal => spec.min_column_spacing,
        LayoutOrientation::Vertical => spec.min_row_spacing,
    }
}

fn uniform_line_spacing(spec: UniformGridSpec) -> f32 {
    match spec.orientation {
        LayoutOrientation::Horizontal => spec.min_row_spacing,
        LayoutOrientation::Vertical => spec.min_column_spacing,
    }
}

fn uniform_minor_item_size_with_spacing(
    spec: UniformGridSpec,
    effective: EffectiveItemSize,
) -> f32 {
    let spacing = uniform_min_item_spacing(spec) as f64;
    match uniform_scroll_orientation(spec.orientation) {
        ScrollOrientation::Vertical => (effective.width + spacing) as f32,
        ScrollOrientation::Horizontal => (effective.height + spacing) as f32,
    }
}

fn uniform_major_item_size_with_spacing(
    spec: UniformGridSpec,
    effective: EffectiveItemSize,
) -> f32 {
    let spacing = uniform_line_spacing(spec) as f64;
    match uniform_scroll_orientation(spec.orientation) {
        ScrollOrientation::Vertical => (effective.height + spacing) as f32,
        ScrollOrientation::Horizontal => (effective.width + spacing) as f32,
    }
}

/// WinUI's `CalculateExtraPixelsInLine`: the integer pixels per item left
/// over in a line, using C++ integer truncation for both the item count and
/// the remaining-space division.
fn extra_pixels_in_line(
    max_items_per_line: u32,
    available_minor: f64,
    item_size_minor: f64,
    minor_item_spacing: f64,
) -> f64 {
    let ratio = available_minor / (item_size_minor + minor_item_spacing);
    let max_one = 1.0_f64.max(ratio);
    let num_items_based_on_size = if max_one.is_finite() {
        max_one as u32
    } else if max_one == f64::INFINITY {
        u32::MAX
    } else {
        0
    };
    let num_items = if num_items_based_on_size == 0 {
        max_items_per_line
    } else {
        num_items_based_on_size.min(max_items_per_line)
    };
    let used_space = num_items as f64 * (item_size_minor + minor_item_spacing) - minor_item_spacing;
    let remaining_space = (available_minor - used_space) as i32;
    if num_items > i32::MAX as u32 {
        return (remaining_space as f64 / num_items as f64).trunc();
    }
    let denominator = num_items as i32;
    if denominator <= 0 {
        return 0.0;
    }
    (remaining_space / denominator) as f64
}

/// WinUI's `UniformGridLayoutState::CalculateAvailableSize`.
fn uniform_calculate_available_size(
    spec: UniformGridSpec,
    available: Size<f32>,
    max_items_per_line: u32,
) -> Size<f32> {
    match spec.orientation {
        LayoutOrientation::Horizontal => {
            if !spec.min_item_width.is_nan() && available.width.is_finite() {
                let mut allowed_column_width = spec.min_item_width as f64;
                if spec.stretch != UniformGridLayoutItemsStretch::None {
                    allowed_column_width += extra_pixels_in_line(
                        max_items_per_line,
                        available.width as f64,
                        spec.min_item_width as f64,
                        spec.min_column_spacing as f64,
                    );
                }
                Size::new(allowed_column_width as f32, available.height)
            } else {
                available
            }
        }
        LayoutOrientation::Vertical => {
            if !spec.min_item_height.is_nan() && available.height.is_finite() {
                let mut allowed_row_height = spec.min_item_height as f64;
                if spec.stretch != UniformGridLayoutItemsStretch::None {
                    allowed_row_height += extra_pixels_in_line(
                        max_items_per_line,
                        available.height as f64,
                        spec.min_item_height as f64,
                        spec.min_row_spacing as f64,
                    );
                }
                Size::new(available.width, allowed_row_height as f32)
            } else {
                available
            }
        }
    }
}

/// WinUI's `UniformGridLayoutState::SetSize`.
fn uniform_set_size(
    desired_item_size: Size<f32>,
    spec: UniformGridSpec,
    available: Size<f32>,
    max_items_per_line: u32,
) -> EffectiveItemSize {
    let mut effective_width = if spec.min_item_width.is_nan() {
        desired_item_size.width as f64
    } else {
        spec.min_item_width as f64
    };
    let mut effective_height = if spec.min_item_height.is_nan() {
        desired_item_size.height as f64
    } else {
        spec.min_item_height as f64
    };
    let available_minor = match spec.orientation {
        LayoutOrientation::Horizontal => available.width,
        LayoutOrientation::Vertical => available.height,
    };
    let minor_item_spacing = match spec.orientation {
        LayoutOrientation::Vertical => spec.min_row_spacing,
        LayoutOrientation::Horizontal => spec.min_column_spacing,
    } as f64;
    let item_size_minor = match spec.orientation {
        LayoutOrientation::Horizontal => effective_width,
        LayoutOrientation::Vertical => effective_height,
    };
    let mut extra_minor_pixels = 0.0_f64;
    if available_minor.is_finite() {
        extra_minor_pixels = extra_pixels_in_line(
            max_items_per_line,
            available_minor as f64,
            item_size_minor,
            minor_item_spacing,
        );
    }
    match spec.stretch {
        UniformGridLayoutItemsStretch::None => {}
        UniformGridLayoutItemsStretch::Fill => match spec.orientation {
            LayoutOrientation::Horizontal => effective_width += extra_minor_pixels,
            LayoutOrientation::Vertical => effective_height += extra_minor_pixels,
        },
        UniformGridLayoutItemsStretch::Uniform => {
            let item_size_major = match spec.orientation {
                LayoutOrientation::Horizontal => effective_height,
                LayoutOrientation::Vertical => effective_width,
            };
            let extra_major_pixels = if extra_minor_pixels == 0.0 {
                0.0
            } else if item_size_minor > 0.0 && item_size_minor.is_finite() {
                item_size_major * (extra_minor_pixels / item_size_minor)
            } else {
                0.0
            };
            let extra_major_pixels = if extra_major_pixels.is_finite() {
                extra_major_pixels
            } else {
                0.0
            };
            match spec.orientation {
                LayoutOrientation::Horizontal => {
                    effective_width += extra_minor_pixels;
                    effective_height += extra_major_pixels;
                }
                LayoutOrientation::Vertical => {
                    effective_height += extra_minor_pixels;
                    effective_width += extra_major_pixels;
                }
            }
        }
    }
    EffectiveItemSize {
        width: sanitize_effective(effective_width),
        height: sanitize_effective(effective_height),
    }
}

fn sanitize_effective(value: f64) -> f64 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn uniform_ensure_element_size(
    context: &mut NonVirtualizingLayoutContext<'_>,
    spec: UniformGridSpec,
    available: Size<f32>,
) -> EffectiveItemSize {
    let count = context.children_count();
    if count == 0 {
        return EffectiveItemSize {
            width: 0.0,
            height: 0.0,
        };
    }
    let raw_maximum = spec.maximum_rows_or_columns as u32;
    let max_items_per_line = if raw_maximum == 0 { 1 } else { raw_maximum };
    let available_for_first = uniform_calculate_available_size(spec, available, max_items_per_line);
    let desired = sanitize_size(context.measure_child(0, available_for_first));
    uniform_set_size(desired, spec, available, max_items_per_line)
}

fn uniform_items_per_line(
    spec: UniformGridSpec,
    effective: EffectiveItemSize,
    available: Size<f32>,
) -> u32 {
    let scroll = uniform_scroll_orientation(spec.orientation);
    let available_minor = flow_minor(available, scroll);
    let maximum_rows_or_columns = (spec.maximum_rows_or_columns as u32).max(1);
    if available_minor.is_finite() {
        let numerator = available_minor as f64 + uniform_min_item_spacing(spec) as f64;
        let denominator = uniform_minor_item_size_with_spacing(spec, effective) as f64;
        let ratio = numerator / denominator;
        let items = if ratio.is_finite() {
            ratio as u32
        } else if ratio == f64::INFINITY {
            u32::MAX
        } else {
            0
        };
        items.max(1).min(maximum_rows_or_columns)
    } else {
        maximum_rows_or_columns
    }
}

fn uniform_major_size(
    spec: UniformGridSpec,
    items_count: usize,
    items_per_line: u32,
    major_item_size_with_spacing: f32,
) -> f32 {
    let items_per_line = items_per_line.max(1) as u64;
    let items_count = items_count as u64;
    let full_lines_count = items_count / items_per_line;
    let partial_line_count = if items_count.is_multiple_of(items_per_line) {
        0
    } else {
        1
    };
    let total_lines_count = full_lines_count + partial_line_count;
    if total_lines_count > 0 {
        total_lines_count as f32 * major_item_size_with_spacing - uniform_line_spacing(spec)
    } else {
        0.0
    }
}

/// WinUI's `UniformGridLayout::Algorithm_GetExtent` for a non-virtualizing
/// context where every item is realized (the first item is at index 0 and
/// the last at `items_count - 1`).
fn uniform_grid_extent(
    spec: UniformGridSpec,
    effective: EffectiveItemSize,
    available: Size<f32>,
    items_count: usize,
) -> Size<f32> {
    if items_count == 0 {
        return Size::new(0.0, 0.0);
    }
    let scroll = uniform_scroll_orientation(spec.orientation);
    let available_minor = flow_minor(available, scroll);
    let maximum_rows_or_columns = (spec.maximum_rows_or_columns as u32).max(1);
    let items_per_line = if available_minor.is_finite() {
        let numerator = available_minor as f64 + uniform_min_item_spacing(spec) as f64;
        let denominator = uniform_minor_item_size_with_spacing(spec, effective) as f64;
        let ratio = numerator / denominator;
        let items = if ratio.is_finite() {
            ratio as u32
        } else if ratio == f64::INFINITY {
            u32::MAX
        } else {
            0
        };
        items.max(1).min(maximum_rows_or_columns)
    } else {
        items_count.min(maximum_rows_or_columns as usize) as u32
    };
    let items_per_line = items_per_line.max(1);
    let minor_item_size_with_spacing = uniform_minor_item_size_with_spacing(spec, effective);
    let line_size = uniform_major_item_size_with_spacing(spec, effective);
    let minor_size = if available_minor.is_finite()
        && spec.stretch == UniformGridLayoutItemsStretch::Fill
    {
        available_minor
    } else {
        ((items_per_line as f32) * minor_item_size_with_spacing - uniform_min_item_spacing(spec))
            .max(0.0)
    };
    let major_size = uniform_major_size(spec, items_count, items_per_line, line_size);
    flow_size(minor_size, major_size, scroll)
}

fn uniform_generate_layout(
    spec: UniformGridSpec,
    effective: EffectiveItemSize,
    items_per_line: u32,
    items_count: usize,
    scroll: ScrollOrientation,
) -> Vec<FlowRect> {
    let mut rects = Vec::with_capacity(items_count);
    if items_count == 0 {
        return rects;
    }
    let minor_item_size = match scroll {
        ScrollOrientation::Vertical => effective.width as f32,
        ScrollOrientation::Horizontal => effective.height as f32,
    };
    let major_item_size = match scroll {
        ScrollOrientation::Vertical => effective.height as f32,
        ScrollOrientation::Horizontal => effective.width as f32,
    };
    let minor_spacing = uniform_min_item_spacing(spec);
    let line_spacing = uniform_line_spacing(spec);
    let anchor = FlowRect {
        minor_start: 0.0,
        major_start: 0.0,
        minor_size: minor_item_size,
        major_size: major_item_size,
    };
    rects.push(anchor);
    let mut previous = anchor;
    let mut line_offset = anchor.major_start;
    let mut line_major_size = anchor.major_size;
    let mut count_in_line = 1_u64;
    let limit = (items_per_line.max(1)) as u64;
    for _ in 1..items_count {
        let mut current = FlowRect {
            minor_start: 0.0,
            major_start: 0.0,
            minor_size: minor_item_size,
            major_size: major_item_size,
        };
        if count_in_line >= limit {
            current.minor_start = 0.0;
            current.major_start = previous.major_start + line_major_size + line_spacing;
            line_major_size = current.major_size;
            line_offset = current.major_start;
            count_in_line = 1;
        } else {
            current.minor_start = previous.minor_start + previous.minor_size + minor_spacing;
            current.major_start = line_offset;
            line_major_size = line_major_size.max(current.major_size);
            count_in_line += 1;
        }
        rects.push(current);
        previous = current;
    }
    rects
}

fn uniform_line_alignment(justification: UniformGridLayoutItemsJustification) -> LineAlignment {
    match justification {
        UniformGridLayoutItemsJustification::Start => LineAlignment::Start,
        UniformGridLayoutItemsJustification::Center => LineAlignment::Center,
        UniformGridLayoutItemsJustification::End => LineAlignment::End,
        UniformGridLayoutItemsJustification::SpaceAround => LineAlignment::SpaceAround,
        UniformGridLayoutItemsJustification::SpaceBetween => LineAlignment::SpaceBetween,
        UniformGridLayoutItemsJustification::SpaceEvenly => LineAlignment::SpaceEvenly,
    }
}

fn uniform_grid_measure(
    context: &mut NonVirtualizingLayoutContext<'_>,
    spec: UniformGridSpec,
    available_size: Size<f32>,
) -> Size<f32> {
    let available_size = sanitize_available_size(available_size);
    let effective = uniform_ensure_element_size(context, spec, available_size);
    let items_count = context.children_count();
    uniform_grid_extent(spec, effective, available_size, items_count)
}

fn uniform_grid_arrange(
    context: &mut NonVirtualizingLayoutContext<'_>,
    spec: UniformGridSpec,
    available_size: Size<f32>,
    final_size: Size<f32>,
) -> Size<f32> {
    let available_size = sanitize_available_size(available_size);
    let effective = uniform_ensure_element_size(context, spec, available_size);
    let items_count = context.children_count();
    let scroll = uniform_scroll_orientation(spec.orientation);
    let items_per_line = uniform_items_per_line(spec, effective, available_size);
    let rects = uniform_generate_layout(spec, effective, items_per_line, items_count, scroll);
    let extent = uniform_grid_extent(spec, effective, available_size, items_count);
    flow_arrange(
        context,
        rects,
        scroll,
        available_size,
        final_size,
        uniform_line_alignment(spec.justification),
        true,
        extent,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::{
        ApproxTextEngine, Borders, Bounds, Color, Core, EventKind, EventPayload, MountItem, Points,
        Size,
        element::{JsEvent, LayoutDirection, Root},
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
        hidden: bool,
    }

    /// Accumulated mount state across incremental batches.
    #[derive(Default)]
    struct Tree {
        labels: HashMap<u32, String>,
        frames: HashMap<u32, Bounds<Points>>,
        styles: HashMap<u32, StyleSample>,
        parents: HashMap<u32, u32>,
        children: HashMap<u32, Vec<u32>>,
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
                    MountItem::ViewStyle { id, style } => {
                        self.styles.insert(
                            *id,
                            StyleSample {
                                background: style.background_color,
                                borders: style.borders,
                                corner_radius: style.corner_radius,
                                overflow_hidden: style.overflow_hidden,
                                hidden: style.hidden,
                            },
                        );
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
                            && let Some(position) = siblings.iter().position(|c| c == &before)
                        {
                            siblings.insert(position, *child);
                        } else {
                            siblings.push(*child);
                        }
                    }
                    MountItem::Remove { id } | MountItem::Delete { id } => {
                        self.removed.insert(*id);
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

        fn frame_opt(&self, label: &str) -> Option<Bounds<Points>> {
            let id = self.labels.iter().find_map(|(id, current)| {
                (current == label && !self.removed.contains(id)).then_some(*id)
            })?;
            let mut frame = *self.frames.get(&id)?;
            let mut current = id;
            // Mount frames are relative to the direct superview. The panel
            // wraps every child in an unlabelled clipping cell, so climb
            // through unlabelled ancestors to report the frame relative to the
            // nearest labelled ancestor (the surrounding controls).
            while let Some(&parent) = self.parents.get(&current) {
                if self.labels.contains_key(&parent) {
                    break;
                }
                let Some(parent_frame) = self.frames.get(&parent).copied() else {
                    break;
                };
                frame.origin.x.0 += parent_frame.origin.x.0;
                frame.origin.y.0 += parent_frame.origin.y.0;
                current = parent;
            }
            Some(frame)
        }

        fn frame(&self, label: &str) -> Bounds<Points> {
            self.frame_opt(label)
                .unwrap_or_else(|| panic!("missing frame for `{label}`"))
        }

        fn parent_of(&self, id: u32) -> u32 {
            self.parents
                .get(&id)
                .copied()
                .unwrap_or_else(|| panic!("missing parent for node {id:?}"))
        }

        fn style_of(&self, id: u32) -> StyleSample {
            self.styles.get(&id).copied().unwrap_or(StyleSample {
                background: Color::rgba(0, 0, 0, 0),
                borders: Borders::NONE,
                corner_radius: Corners::all(None),
                overflow_hidden: false,
                hidden: false,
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

        fn order(&self, parent: u32) -> Vec<String> {
            self.children
                .get(&parent)
                .map(|ids| {
                    ids.iter()
                        .filter_map(|id| self.first_label_in_subtree(*id))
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

    fn assert_frame(tree: &Tree, label: &str, expected: (f32, f32, f32, f32)) {
        let actual = xywh(&tree.frame(label));
        assert!(
            (actual.0 - expected.0).abs() <= EPSILON
                && (actual.1 - expected.1).abs() <= EPSILON
                && (actual.2 - expected.2).abs() <= EPSILON
                && (actual.3 - expected.3).abs() <= EPSILON,
            "`{label}`: {actual:?} vs {expected:?}"
        );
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
        let mut rounds = 0;
        loop {
            rounds += 1;
            assert!(rounds < 128, "layout did not settle");
            let mut events = Vec::new();
            core.take_events(&mut events);
            let had_events = !events.is_empty();
            for event in events {
                match event {
                    JsEvent::LayoutListener {
                        host,
                        id,
                        listener,
                        frame,
                    } => {
                        core.component_layout(host, id, &listener, frame);
                    }
                    JsEvent::Event(id, kind, payload) => {
                        core.component_event(id, kind, &payload);
                    }
                    _ => {}
                }
            }
            let mut had_batch = false;
            while let Some(batch) = core.commit() {
                batches += 1;
                had_batch = true;
                tree.apply(&batch.items);
            }
            if !had_events && !had_batch && !core.has_events() {
                break;
            }
        }
        batches
    }

    fn flexible(label: &'static str) -> impl Element + Styled {
        view().label(label)
    }

    #[test]
    fn settings_defaults_and_helpers_follow_winui() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let settings = LayoutPanelSettings::new();
        assert!(settings.layout.get_untracked().is_none());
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

        assert_eq!(LayoutOrientation::default(), LayoutOrientation::Vertical);
        assert_eq!(
            UniformGridLayoutItemsJustification::default(),
            UniformGridLayoutItemsJustification::Start
        );
        assert_eq!(
            UniformGridLayoutItemsStretch::default(),
            UniformGridLayoutItemsStretch::None
        );

        let stack = StackLayout::new();
        assert_eq!(
            stack.orientation.get_untracked(),
            LayoutOrientation::Vertical
        );
        assert_eq!(stack.spacing.get_untracked(), 0.0);
        let grid = UniformGridLayout::new();
        assert_eq!(
            grid.orientation.get_untracked(),
            LayoutOrientation::Horizontal
        );
        assert!(grid.min_item_width.get_untracked().is_nan());
        assert!(grid.min_item_height.get_untracked().is_nan());
        assert_eq!(grid.min_row_spacing.get_untracked(), 0.0);
        assert_eq!(grid.min_column_spacing.get_untracked(), 0.0);
        assert_eq!(
            grid.items_justification.get_untracked(),
            UniformGridLayoutItemsJustification::Start
        );
        assert_eq!(
            grid.items_stretch.get_untracked(),
            UniformGridLayoutItemsStretch::None
        );
        assert_eq!(grid.maximum_rows_or_columns.get_untracked(), -1);

        let built = LayoutPanelSettings::new()
            .layout(StackLayout::new().spacing(-4.0_f32))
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
        assert!(built.layout.get_untracked().is_some());
        assert_eq!(built.padding.get_untracked(), Edges::all(2.0_f32));
        assert!(built.border_brush.is_some());
        assert_eq!(built.border_thickness.get_untracked(), Edges::all(1.0_f32));
        assert!(built.background.is_some());
        assert!(
            built
                .clone()
                .clear_layout()
                .layout
                .get_untracked()
                .is_none()
        );

        assert_eq!(non_negative(12.5), 12.5);
        assert_eq!(non_negative(-1.0), 0.0);
        assert_eq!(non_negative(f32::NAN), 0.0);
        assert_eq!(non_negative(f32::INFINITY), 0.0);
        assert_eq!(spacing_value(-10.0), -10.0);
        assert_eq!(spacing_value(f32::NAN), 0.0);
        assert_eq!(sanitize_available(-5.0), 0.0);
        assert_eq!(sanitize_available(f32::NAN), f32::INFINITY);
        assert_eq!(finite_constraint(f32::INFINITY), None);
        assert_eq!(finite_constraint(-2.0), Some(0.0));
        assert_eq!(finite_constraint(12.0), Some(12.0));
        assert!(auto_or_length(f32::NAN).is_nan());
        assert!(auto_or_length(f32::INFINITY).is_nan());
        assert_eq!(auto_or_length(-3.0), 0.0);
        assert_eq!(auto_or_length(12.0), 12.0);

        // C++ integer truncation in CalculateExtraPixelsInLine.
        assert_eq!(extra_pixels_in_line(10, 400.0, 100.0, 10.0), 26.0);
        assert_eq!(extra_pixels_in_line(10, 150.0, 100.0, 0.0), 50.0);
        assert_eq!(extra_pixels_in_line(10, 90.0, 100.0, 0.0), -10.0);
        assert_eq!(extra_pixels_in_line(2, 400.0, 100.0, 10.0), 95.0);
    }

    #[component]
    fn NoLayoutSpecimen() -> impl IntoElement {
        fluent_layout_panel(LayoutPanelSettings::new(), |panel| {
            panel.child(flexible("free-a")).child(flexible("free-b"))
        })
        .label("free-panel")
        .w(px(400.0_f32))
        .h(px(400.0_f32))
    }

    #[test]
    fn null_layout_overlaps_all_children_in_the_full_inner_rectangle() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<NoLayoutSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "free-panel", (0.0, 0.0, 400.0, 400.0));
        assert_frame(&tree, "free-a", (0.0, 0.0, 400.0, 400.0));
        assert_frame(&tree, "free-b", (0.0, 0.0, 400.0, 400.0));
        assert_eq!(tree.order(tree.id("free-panel")), ["free-a", "free-b"]);
        assert!(tree.style("free-panel").overflow_hidden);
        assert!(!tree.animated);

        // Empty panel with a null layout measures and arranges nothing.
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<EmptySpecimen>(|| ()));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "empty-panel", (0.0, 0.0, 0.0, 0.0));
        assert!(tree.style("empty-panel").overflow_hidden);
        assert!(!tree.animated);
    }

    #[component]
    fn EmptySpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_layout_panel(LayoutPanelSettings::new(), |panel| panel).label("empty-panel"),
        )
    }

    #[component]
    fn OfficialInsetSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new()
                .padding(Edges {
                    top: 4.0_f32,
                    right: 6.0_f32,
                    bottom: 8.0_f32,
                    left: 2.0_f32,
                })
                .border_thickness(Edges {
                    top: 10.0_f32,
                    right: 15.0_f32,
                    bottom: 20.0_f32,
                    left: 5.0_f32,
                })
                .border_brush(AdaptiveColor::rgb(0x103050, 0xE0D0C0)),
            |panel| panel.child(flexible("inset-child")),
        )
        .label("inset-panel")
        .w(px(400.0_f32))
        .h(px(400.0_f32))
    }

    #[test]
    fn padding_and_border_offset_the_child_slot_without_a_layout() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<OfficialInsetSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // WinUI LayoutPanelTests.LayoutPanel_PaddingAndBorderThickness:
        // 400 minus left 5 + right 15 + padding left 2 + right 6 = 372,
        // 400 minus top 10 + bottom 20 + padding top 4 + bottom 8 = 358,
        // origin (5 + 2, 10 + 4) = (7, 14).
        assert_frame(&tree, "inset-panel", (0.0, 0.0, 400.0, 400.0));
        assert_frame(&tree, "inset-child", (7.0, 14.0, 372.0, 358.0));
        assert_eq!(
            tree.style("inset-panel").borders.widths,
            Edges {
                top: Points(10.0),
                right: Points(15.0),
                bottom: Points(20.0),
                left: Points(5.0),
            }
        );
        assert_eq!(
            tree.style("inset-panel").borders.colors,
            [Color::rgba(0x10, 0x30, 0x50, 255); 4]
        );
        assert!(tree.style("inset-panel").overflow_hidden);
        assert!(!tree.animated);

        core.set_appearance(Appearance::Dark);
        flush(&mut core, &mut tree);
        assert_eq!(
            tree.style("inset-panel").borders.colors,
            [Color::rgba(0xE0, 0xD0, 0xC0, 255); 4]
        );
        assert!(!tree.animated);
    }

    #[component]
    fn OfficialStackLayoutSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new()
                .layout(StackLayout::new())
                .padding(Edges {
                    top: 4.0_f32,
                    right: 6.0_f32,
                    bottom: 8.0_f32,
                    left: 2.0_f32,
                })
                .border_thickness(Edges {
                    top: 10.0_f32,
                    right: 15.0_f32,
                    bottom: 20.0_f32,
                    left: 5.0_f32,
                }),
            |panel| {
                panel
                    .child(view().label("stack-first").h(px(50.0_f32)))
                    .child(view().label("stack-second").h(px(50.0_f32)))
            },
        )
        .label("stack-panel")
        .w(px(400.0_f32))
        .h(px(400.0_f32))
    }

    #[test]
    fn stack_layout_slots_are_offset_by_padding_and_border() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<OfficialStackLayoutSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // WinUI LayoutPanelTests.LayoutPanel_StackLayout: 50 DIP tall children
        // inside the 372 × 358 adjusted area at (7, 14).
        assert_frame(&tree, "stack-first", (7.0, 14.0, 372.0, 50.0));
        assert_frame(&tree, "stack-second", (7.0, 64.0, 372.0, 50.0));
        assert!(!tree.animated);
    }

    #[component]
    fn DynamicLayoutSwitchSpecimen() -> impl IntoElement {
        let use_grid = signal(false);
        let layout: Prop<Option<LayoutPanelLayout>> = computed(move || {
            if use_grid.get() {
                Some(LayoutPanelLayout::new(
                    UniformGridLayout::new()
                        .min_item_width(100.0_f32)
                        .min_item_height(100.0_f32),
                ))
            } else {
                Some(LayoutPanelLayout::new(StackLayout::new()))
            }
        })
        .into();
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_layout_panel(LayoutPanelSettings::new().layout_prop(layout), |panel| {
                    panel
                        .child(view().label("dyn-a").h(px(100.0_f32)))
                        .child(view().label("dyn-b").h(px(100.0_f32)))
                })
                .label("dyn-panel")
                .w(px(400.0_f32))
                .h(px(400.0_f32)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Switch layout")
                    .on_press(move || use_grid.set(!use_grid.get_untracked())),
            )
    }

    #[test]
    fn changing_the_layout_reactively_switches_slots_without_animation() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<DynamicLayoutSwitchSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "dyn-a", (0.0, 0.0, 400.0, 100.0));
        assert_frame(&tree, "dyn-b", (0.0, 100.0, 400.0, 100.0));
        assert!(!tree.animated);

        let switch = tree.id("Switch layout");
        assert!(core.component_event(switch, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // UniformGridLayout with 100 × 100 items lays both children in one row.
        assert_frame(&tree, "dyn-a", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "dyn-b", (100.0, 0.0, 100.0, 100.0));
        assert!(!tree.animated, "switching Layout must not animate");

        assert!(core.component_event(switch, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "dyn-a", (0.0, 0.0, 400.0, 100.0));
        assert_frame(&tree, "dyn-b", (0.0, 100.0, 400.0, 100.0));
        assert!(!tree.animated);
    }

    struct SumStackLayout;

    impl NonVirtualizingLayout for SumStackLayout {
        fn measure(
            &self,
            context: &mut NonVirtualizingLayoutContext<'_>,
            available_size: Size<f32>,
        ) -> Size<f32> {
            let mut max_width = 0.0_f32;
            let mut total_height = 0.0_f32;
            for index in 0..context.children_count() {
                let desired = context.measure_child(index, available_size);
                max_width = max_width.max(desired.width);
                total_height += desired.height;
            }
            Size::new(max_width, total_height)
        }

        fn arrange(
            &self,
            context: &mut NonVirtualizingLayoutContext<'_>,
            final_size: Size<f32>,
        ) -> Size<f32> {
            let mut y = 0.0_f32;
            for index in 0..context.children_count() {
                let desired = context.desired_size(index);
                context.arrange_child(
                    index,
                    Bounds::new(
                        Point::new(0.0, y),
                        Size::new(final_size.width, desired.height),
                    ),
                );
                y += desired.height;
            }
            Size::new(final_size.width, y)
        }
    }

    #[component]
    fn CustomLayoutSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new().layout(LayoutPanelLayout::new(SumStackLayout)),
            |panel| {
                panel
                    .child(view().label("custom-a").h(px(100.0_f32)))
                    .child(view().label("custom-b").h(px(100.0_f32)))
            },
        )
        .label("custom-panel")
        .w(px(400.0_f32))
        .h(px(400.0_f32))
    }

    #[test]
    fn custom_non_virtualizing_layout_matches_winui_integration_test() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<CustomLayoutSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // WinUI LayoutPanelTests.LayoutPanel_CustomLayout: a non-virtualizing
        // layout that stacks children vertically and reports the widest child.
        assert_frame(&tree, "custom-panel", (0.0, 0.0, 400.0, 400.0));
        assert_frame(&tree, "custom-a", (0.0, 0.0, 400.0, 100.0));
        assert_frame(&tree, "custom-b", (0.0, 100.0, 400.0, 100.0));
        assert!(!tree.animated);
    }

    #[derive(Clone)]
    struct FeaturedTileLayout {
        spacing: f32,
    }

    impl NonVirtualizingLayout for FeaturedTileLayout {
        fn measure(
            &self,
            context: &mut NonVirtualizingLayoutContext<'_>,
            available_size: Size<f32>,
        ) -> Size<f32> {
            let count = context.children_count();
            let width = if available_size.width.is_infinite() {
                520.0
            } else {
                available_size.width.max(0.0)
            };
            let column_width = (width - self.spacing).max(0.0) / 2.0;
            if count == 0 {
                return Size::new(width, 0.0);
            }
            let first = context.measure_child(0, Size::new(width, f32::INFINITY));
            let mut total_height = first.height.max(0.0);
            let mut index = 1;
            while index < count {
                let first_in_row =
                    context.measure_child(index, Size::new(column_width, f32::INFINITY));
                let second_in_row = if index + 1 < count {
                    Some(context.measure_child(index + 1, Size::new(column_width, f32::INFINITY)))
                } else {
                    None
                };
                let row_height = second_in_row
                    .map(|second| first_in_row.height.max(second.height))
                    .unwrap_or(first_in_row.height);
                total_height += self.spacing + row_height.max(0.0);
                index += 2;
            }
            Size::new(width, total_height)
        }

        fn arrange(
            &self,
            context: &mut NonVirtualizingLayoutContext<'_>,
            final_size: Size<f32>,
        ) -> Size<f32> {
            let count = context.children_count();
            if count == 0 {
                return final_size;
            }
            let column_width = (final_size.width - self.spacing).max(0.0) / 2.0;
            let first_height = context.desired_size(0).height.max(0.0);
            context.arrange_child(
                0,
                Bounds::new(
                    Point::new(0.0, 0.0),
                    Size::new(final_size.width, first_height),
                ),
            );
            let mut y = first_height;
            let mut index = 1;
            while index < count {
                y += self.spacing;
                let first_height = context.desired_size(index).height.max(0.0);
                let second_height = if index + 1 < count {
                    Some(context.desired_size(index + 1).height.max(0.0))
                } else {
                    None
                };
                let row_height = second_height
                    .map(|height| first_height.max(height))
                    .unwrap_or(first_height);
                context.arrange_child(
                    index,
                    Bounds::new(Point::new(0.0, y), Size::new(column_width, row_height)),
                );
                if index + 1 < count {
                    context.arrange_child(
                        index + 1,
                        Bounds::new(
                            Point::new(column_width + self.spacing, y),
                            Size::new(column_width, row_height),
                        ),
                    );
                }
                y += row_height;
                index += 2;
            }
            Size::new(final_size.width, y)
        }
    }

    fn featured_tile(label: &'static str, height: f32) -> impl Element + Styled {
        view().label(label).h(px(height))
    }

    #[component]
    fn GalleryFeaturedSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new()
                .layout(LayoutPanelLayout::new(FeaturedTileLayout { spacing: 8.0 }))
                .padding_all(12.0_f32)
                .border_thickness_all(1.0_f32)
                .border_brush(AdaptiveColor::rgb(0xCCCCCC, 0x333333))
                .corner_radius_all(4.0_f32),
            |panel| {
                panel
                    .child(featured_tile("featured", 96.0))
                    .child(featured_tile("second", 72.0))
                    .child(featured_tile("third", 92.0))
                    .child(featured_tile("fourth", 80.0))
                    .child(featured_tile("fifth", 64.0))
                    .child(featured_tile("sixth", 88.0))
                    .child(featured_tile("seventh", 68.0))
                    .child(featured_tile("eighth", 76.0))
                    .child(featured_tile("ninth", 96.0))
            },
        )
        .label("featured-panel")
        .w(px(560.0_f32))
        .h(px(520.0_f32))
    }

    #[test]
    fn gallery_featured_tile_layout_matches_the_official_sample() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GalleryFeaturedSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // 560 outer - 2 border - 24 padding = 534 inner width.
        // columns: (534 - 8) / 2 = 263.
        assert_frame(&tree, "featured-panel", (0.0, 0.0, 560.0, 520.0));
        assert_eq!(xywh(&tree.frame("featured")), (13.0, 13.0, 534.0, 96.0));
        // Cell frames expose the arranged slots; child frames expose ink size.
        assert_eq!(
            xywh(&tree.frame_of(tree.parent_of(tree.id("featured")))),
            (13.0, 13.0, 534.0, 96.0)
        );
        assert_eq!(
            xywh(&tree.frame_of(tree.parent_of(tree.id("second")))),
            (13.0, 117.0, 263.0, 92.0)
        );
        assert_eq!(
            xywh(&tree.frame_of(tree.parent_of(tree.id("third")))),
            (284.0, 117.0, 263.0, 92.0)
        );
        assert_eq!(
            xywh(&tree.frame_of(tree.parent_of(tree.id("fourth")))),
            (13.0, 217.0, 263.0, 80.0)
        );
        assert_eq!(
            xywh(&tree.frame_of(tree.parent_of(tree.id("fifth")))),
            (284.0, 217.0, 263.0, 80.0)
        );
        assert_eq!(
            xywh(&tree.frame_of(tree.parent_of(tree.id("sixth")))),
            (13.0, 305.0, 263.0, 88.0)
        );
        assert_eq!(
            xywh(&tree.frame_of(tree.parent_of(tree.id("seventh")))),
            (284.0, 305.0, 263.0, 88.0)
        );
        assert_eq!(
            xywh(&tree.frame_of(tree.parent_of(tree.id("eighth")))),
            (13.0, 401.0, 263.0, 96.0)
        );
        assert_eq!(
            xywh(&tree.frame_of(tree.parent_of(tree.id("ninth")))),
            (284.0, 401.0, 263.0, 96.0)
        );

        // Shorter children in a pair are centered vertically inside the row
        // slot, matching WinUI's default Stretch alignment.
        assert_frame(&tree, "second", (13.0, 127.0, 263.0, 72.0));
        assert_frame(&tree, "third", (284.0, 117.0, 263.0, 92.0));
        assert_frame(&tree, "fifth", (284.0, 225.0, 263.0, 64.0));
        assert_frame(&tree, "seventh", (284.0, 315.0, 263.0, 68.0));
        assert!(!tree.animated);
    }

    #[test]
    fn featured_tile_layout_falls_back_to_520_when_width_is_unbounded() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let layout = FeaturedTileLayout { spacing: 8.0 };
        let mut context =
            NonVirtualizingLayoutContext::new(0, Size::new(f32::INFINITY, f32::INFINITY), &[]);
        assert_eq!(
            layout.measure(&mut context, Size::new(f32::INFINITY, f32::INFINITY)),
            Size::new(520.0, 0.0)
        );
        let mut context =
            NonVirtualizingLayoutContext::new(0, Size::new(f32::INFINITY, f32::INFINITY), &[]);
        assert_eq!(
            layout.arrange(&mut context, Size::new(520.0, 100.0)),
            Size::new(520.0, 100.0)
        );
    }

    #[component]
    fn UniformBasicSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new().layout(
                UniformGridLayout::new()
                    .min_item_width(100.0_f32)
                    .min_item_height(50.0_f32)
                    .min_column_spacing(10.0_f32)
                    .min_row_spacing(20.0_f32),
            ),
            |panel| {
                panel
                    .child(flexible("u0"))
                    .child(flexible("u1"))
                    .child(flexible("u2"))
            },
        )
        .label("uniform-panel")
        .w(px(400.0_f32))
        .h(px(300.0_f32))
    }

    #[test]
    fn uniform_grid_default_horizontal_layout_places_items_in_rows() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<UniformBasicSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "uniform-panel", (0.0, 0.0, 400.0, 300.0));
        assert_frame(&tree, "u0", (0.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "u1", (110.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "u2", (220.0, 0.0, 100.0, 50.0));
        assert!(!tree.animated);
    }

    #[component]
    fn UniformJustifySpecimen() -> impl IntoElement {
        let justification = signal(UniformGridLayoutItemsJustification::Start);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_layout_panel(
                    LayoutPanelSettings::new().layout(
                        UniformGridLayout::new()
                            .min_item_width(100.0_f32)
                            .min_item_height(50.0_f32)
                            .min_column_spacing(10.0_f32)
                            .items_justification(justification),
                    ),
                    |panel| {
                        panel
                            .child(flexible("j0"))
                            .child(flexible("j1"))
                            .child(flexible("j2"))
                    },
                )
                .label("justify-panel")
                .w(px(400.0_f32))
                .h(px(300.0_f32)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Next justification")
                    .on_press(move || {
                        justification.set(match justification.get_untracked() {
                            UniformGridLayoutItemsJustification::Start => {
                                UniformGridLayoutItemsJustification::Center
                            }
                            UniformGridLayoutItemsJustification::Center => {
                                UniformGridLayoutItemsJustification::End
                            }
                            UniformGridLayoutItemsJustification::End => {
                                UniformGridLayoutItemsJustification::SpaceBetween
                            }
                            _ => UniformGridLayoutItemsJustification::Start,
                        });
                    }),
            )
    }

    #[test]
    fn uniform_grid_justification_distributes_remaining_minor_space() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<UniformJustifySpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "j0", (0.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "j1", (110.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "j2", (220.0, 0.0, 100.0, 50.0));
        assert!(!tree.animated);

        let button = tree.id("Next justification");
        assert!(core.component_event(button, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // Line used width 320, leftover 80: Center adds 40 before each line.
        assert_frame(&tree, "j0", (40.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "j1", (150.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "j2", (260.0, 0.0, 100.0, 50.0));
        assert!(!tree.animated);

        assert!(core.component_event(button, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // End shifts the line by 80.
        assert_frame(&tree, "j0", (80.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "j1", (190.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "j2", (300.0, 0.0, 100.0, 50.0));
        assert!(!tree.animated);

        assert!(core.component_event(button, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // SpaceBetween places the 80 leftover entirely between the 3 items.
        assert_frame(&tree, "j0", (0.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "j1", (150.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "j2", (300.0, 0.0, 100.0, 50.0));
        assert!(!tree.animated);
    }

    fn stretch_grid(stretch: UniformGridLayoutItemsStretch) -> impl Styled + Accessible {
        fluent_layout_panel(
            LayoutPanelSettings::new().layout(
                UniformGridLayout::new()
                    .min_item_width(100.0_f32)
                    .min_item_height(50.0_f32)
                    .items_stretch(stretch),
            ),
            |panel| {
                panel
                    .child(flexible("s0"))
                    .child(flexible("s1"))
                    .child(flexible("s2"))
            },
        )
        .label("stretch-panel")
        .w(px(350.0_f32))
        .h(px(300.0_f32))
    }

    #[component]
    fn UniformFillSpecimen() -> impl IntoElement {
        stretch_grid(UniformGridLayoutItemsStretch::Fill)
    }

    #[component]
    fn UniformFillStretchSpecimen() -> impl IntoElement {
        stretch_grid(UniformGridLayoutItemsStretch::Uniform)
    }

    #[test]
    fn uniform_grid_stretch_fill_and_uniform_follow_winui_extra_pixel_math() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<UniformFillSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // 350 DIP line with three 100 DIP items: (350 - 300) / 3 = 16 extra
        // DIP per item (truncated), so each slot is 116 × 50 at x = 0, 116, 232.
        assert_frame(&tree, "s0", (0.0, 0.0, 116.0, 50.0));
        assert_frame(&tree, "s1", (116.0, 0.0, 116.0, 50.0));
        assert_frame(&tree, "s2", (232.0, 0.0, 116.0, 50.0));
        assert!(!tree.animated);

        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<UniformFillStretchSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Uniform also scales the major axis: 50 * (16 / 100) = 8 extra height.
        assert_frame(&tree, "s0", (0.0, 0.0, 116.0, 58.0));
        assert_frame(&tree, "s1", (116.0, 0.0, 116.0, 58.0));
        assert_frame(&tree, "s2", (232.0, 0.0, 116.0, 58.0));
        assert!(!tree.animated);
    }

    #[component]
    fn UniformAutoItemSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new().layout(UniformGridLayout::new()),
            |panel| {
                panel
                    .child(view().label("auto-first").w(px(60.0_f32)).h(px(40.0_f32)))
                    .child(
                        view()
                            .label("auto-second")
                            .w(px(200.0_f32))
                            .h(px(200.0_f32)),
                    )
                    .child(view().label("auto-third").w(px(30.0_f32)).h(px(20.0_f32)))
            },
        )
        .label("auto-panel")
        .w(px(400.0_f32))
        .h(px(200.0_f32))
    }

    #[test]
    fn uniform_grid_auto_item_size_uses_the_first_childs_desired_size() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<UniformAutoItemSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "auto-panel", (0.0, 0.0, 400.0, 200.0));
        assert_frame(&tree, "auto-first", (0.0, 0.0, 60.0, 40.0));
        // The larger second child overflows its 60 × 40 cell at its start.
        assert_frame(&tree, "auto-second", (60.0, 0.0, 200.0, 200.0));
        // A smaller explicit child is centered inside its 60 × 40 cell.
        assert_frame(&tree, "auto-third", (135.0, 10.0, 30.0, 20.0));
        let second_cell = tree.parent_of(tree.id("auto-second"));
        assert_eq!(xywh(&tree.frame_of(second_cell)), (60.0, 0.0, 60.0, 40.0));
        assert!(tree.style_of(second_cell).overflow_hidden);
        assert!(!tree.animated);
    }

    #[component]
    fn UniformMaximumSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new().layout(
                UniformGridLayout::new()
                    .min_item_width(100.0_f32)
                    .min_item_height(100.0_f32)
                    .maximum_rows_or_columns(2_i32),
            ),
            |panel| {
                panel
                    .child(flexible("m0"))
                    .child(flexible("m1"))
                    .child(flexible("m2"))
                    .child(flexible("m3"))
                    .child(flexible("m4"))
            },
        )
        .label("max-panel")
        .w(px(400.0_f32))
        .h(px(400.0_f32))
    }

    #[test]
    fn uniform_grid_maximum_rows_or_columns_limits_items_per_line() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<UniformMaximumSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "m0", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "m1", (100.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "m2", (0.0, 100.0, 100.0, 100.0));
        assert_frame(&tree, "m3", (100.0, 100.0, 100.0, 100.0));
        assert_frame(&tree, "m4", (0.0, 200.0, 100.0, 100.0));
        assert!(!tree.animated);
    }

    #[component]
    fn UniformVerticalSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new().layout(
                UniformGridLayout::new()
                    .vertical()
                    .min_item_width(100.0_f32)
                    .min_item_height(50.0_f32)
                    .min_column_spacing(10.0_f32)
                    .min_row_spacing(20.0_f32),
            ),
            |panel| {
                panel
                    .child(flexible("v0"))
                    .child(flexible("v1"))
                    .child(flexible("v2"))
            },
        )
        .label("vertical-panel")
        .w(px(400.0_f32))
        .h(px(300.0_f32))
    }

    #[test]
    fn uniform_grid_vertical_orientation_flows_top_to_bottom_before_wrapping() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<UniformVerticalSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Vertical UniformGridLayout scrolls horizontally: four items fit in
        // a 300 DIP tall column at 50 DIP each plus 20 DIP row spacing, so all
        // three items share column 0 at x = 0 and y = 0, 70, 140.
        assert_frame(&tree, "v0", (0.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "v1", (0.0, 70.0, 100.0, 50.0));
        assert_frame(&tree, "v2", (0.0, 140.0, 100.0, 50.0));
        assert!(!tree.animated);
    }

    fn small_block(label: &'static str) -> impl Element + Styled {
        view().label(label).w(px(40.0_f32)).h(px(40.0_f32))
    }

    #[component]
    fn StackSwitchSpecimen() -> impl IntoElement {
        let horizontal = signal(false);
        let spacing = signal(8.0_f32);
        let orientation: Prop<LayoutOrientation> = computed(move || {
            if horizontal.get() {
                LayoutOrientation::Horizontal
            } else {
                LayoutOrientation::Vertical
            }
        })
        .into();
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_layout_panel(
                    LayoutPanelSettings::new()
                        .layout(StackLayout::new().orientation(orientation).spacing(spacing)),
                    |panel| {
                        panel
                            .child(small_block("red"))
                            .child(small_block("blue"))
                            .child(small_block("green"))
                            .child(small_block("yellow"))
                    },
                )
                .label("stack-gallery")
                .w(px(200.0_f32))
                .h(px(200.0_f32)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Switch stack orientation")
                    .on_press(move || horizontal.set(!horizontal.get_untracked())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Toggle stack spacing")
                    .on_press(move || {
                        spacing.set(if spacing.get_untracked() == 8.0 {
                            20.0
                        } else {
                            8.0
                        });
                    }),
            )
    }

    #[test]
    fn stack_layout_orientation_and_spacing_reflow_without_animation() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<StackSwitchSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Vertical StackLayout stretches the cross axis to 200 DIP, so the
        // explicit 40 DIP children center horizontally at x = 80.
        assert_frame(&tree, "stack-gallery", (0.0, 0.0, 200.0, 200.0));
        assert_frame(&tree, "red", (80.0, 0.0, 40.0, 40.0));
        assert_frame(&tree, "blue", (80.0, 48.0, 40.0, 40.0));
        assert_frame(&tree, "green", (80.0, 96.0, 40.0, 40.0));
        assert_frame(&tree, "yellow", (80.0, 144.0, 40.0, 40.0));
        assert!(!tree.animated);

        let toggle = tree.id("Switch stack orientation");
        assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // Horizontal StackLayout stretches the cross axis to 200 DIP tall, so
        // children center vertically at y = 80 and advance left to right.
        assert_frame(&tree, "red", (0.0, 80.0, 40.0, 40.0));
        assert_frame(&tree, "blue", (48.0, 80.0, 40.0, 40.0));
        assert_frame(&tree, "green", (96.0, 80.0, 40.0, 40.0));
        assert_frame(&tree, "yellow", (144.0, 80.0, 40.0, 40.0));
        assert!(
            !tree.animated,
            "changing StackLayout orientation must not animate"
        );

        let spacing = tree.id("Toggle stack spacing");
        assert!(core.component_event(spacing, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "blue", (60.0, 80.0, 40.0, 40.0));
        assert_frame(&tree, "green", (120.0, 80.0, 40.0, 40.0));
        assert_frame(&tree, "yellow", (180.0, 80.0, 40.0, 40.0));
        assert!(
            !tree.animated,
            "changing StackLayout Spacing must not animate"
        );

        assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "red", (80.0, 0.0, 40.0, 40.0));
        assert_frame(&tree, "blue", (80.0, 60.0, 40.0, 40.0));
        assert_frame(&tree, "yellow", (80.0, 180.0, 40.0, 40.0));
        assert!(!tree.animated);
    }

    #[component]
    fn NegativeStackSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new().layout(StackLayout::new().spacing(-10.0_f32)),
            |panel| {
                panel
                    .child(view().label("neg1").w(px(40.0_f32)).h(px(40.0_f32)))
                    .child(view().label("neg2").w(px(40.0_f32)).h(px(40.0_f32)))
                    .child(view().label("neg3").w(px(40.0_f32)).h(px(40.0_f32)))
            },
        )
        .label("negative-panel")
        .w(px(100.0_f32))
    }

    #[test]
    fn stack_layout_negative_spacing_overlaps_children_and_reduces_extent() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<NegativeStackSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Extent: 3 * (40 - 10) + 10 = 100 DIP tall.
        assert_frame(&tree, "negative-panel", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "neg1", (30.0, 0.0, 40.0, 40.0));
        assert_frame(&tree, "neg2", (30.0, 30.0, 40.0, 40.0));
        assert_frame(&tree, "neg3", (30.0, 60.0, 40.0, 40.0));
        assert!(!tree.animated);
    }

    #[component]
    fn HorizontalStackSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new().layout(StackLayout::new().horizontal().spacing(6.0_f32)),
            |panel| {
                panel
                    .child(view().label("h1").w(px(50.0_f32)).h(px(30.0_f32)))
                    .child(view().label("h2").w(px(70.0_f32)).h(px(30.0_f32)))
            },
        )
        .label("horizontal-panel")
        .w(px(300.0_f32))
        .h(px(100.0_f32))
    }

    #[test]
    fn horizontal_stack_layout_stretches_the_cross_axis_and_advances_major_axis() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<HorizontalStackSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Slots stretch to 100 DIP tall; explicit 30 DIP children center at y=35.
        assert_frame(&tree, "h1", (0.0, 35.0, 50.0, 30.0));
        assert_frame(&tree, "h2", (56.0, 35.0, 70.0, 30.0));
        assert!(!tree.animated);
    }

    #[component]
    fn ReactiveChromeSpecimen() -> impl IntoElement {
        let wide_padding = signal(false);
        let recolor = signal(false);
        let padding: Prop<Edges<f32>> = computed(move || {
            if wide_padding.get() {
                Edges::all(20.0_f32)
            } else {
                Edges::all(10.0_f32)
            }
        })
        .into();
        let background: Prop<AdaptiveColor> = computed(move || {
            if recolor.get() {
                AdaptiveColor::rgb(0x0000FF, 0xFFFF00)
            } else {
                AdaptiveColor::rgb(0xFF0000, 0x00FF00)
            }
        })
        .into();
        let border: Prop<AdaptiveColor> = computed(move || {
            if recolor.get() {
                AdaptiveColor::rgb(0x00FF00, 0xFF00FF)
            } else {
                AdaptiveColor::rgb(0x112233, 0xAABBCC)
            }
        })
        .into();
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_layout_panel(
                    LayoutPanelSettings::new()
                        .layout(StackLayout::new().spacing(8.0_f32))
                        .padding(padding)
                        .border_thickness_all(1.0_f32)
                        .border_brush(border)
                        .corner_radius(Corners {
                            top_left: 8.0_f32,
                            top_right: 4.0_f32,
                            bottom_right: 2.0_f32,
                            bottom_left: 6.0_f32,
                        })
                        .background(background),
                    |panel| {
                        panel
                            .child(view().label("chrome-a").h(px(20.0_f32)))
                            .child(view().label("chrome-b").h(px(30.0_f32)))
                    },
                )
                .label("reactive-chrome")
                .w(px(200.0_f32))
                .h(px(120.0_f32)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Widen padding")
                    .on_press(move || wide_padding.set(!wide_padding.get_untracked())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Recolor layout panel")
                    .on_press(move || recolor.set(!recolor.get_untracked())),
            )
    }

    #[test]
    fn reactive_padding_border_background_and_corner_radius_apply_without_animation() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ReactiveChromeSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // 200 - 2*(10 padding + 1 border) = 178 inner width, origin (11,11).
        assert_frame(&tree, "chrome-a", (11.0, 11.0, 178.0, 20.0));
        assert_frame(&tree, "chrome-b", (11.0, 39.0, 178.0, 30.0));
        let style = tree.style("reactive-chrome");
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
        assert!(style.overflow_hidden);
        assert!(!tree.animated);

        let padding_button = tree.id("Widen padding");
        assert!(core.component_event(padding_button, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // 200 - 2*(20 + 1) = 158 at (21, 21).
        assert_frame(&tree, "chrome-a", (21.0, 21.0, 158.0, 20.0));
        assert_frame(&tree, "chrome-b", (21.0, 49.0, 158.0, 30.0));
        assert!(!tree.animated);

        let color_button = tree.id("Recolor layout panel");
        assert!(core.component_event(color_button, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        let style = tree.style("reactive-chrome");
        assert_eq!(style.background, Color::rgba(0, 0, 255, 255));
        assert_eq!(style.borders.colors, [Color::rgba(0, 255, 0, 255); 4]);
        assert!(!tree.animated);

        core.set_appearance(Appearance::Dark);
        flush(&mut core, &mut tree);
        let style = tree.style("reactive-chrome");
        assert_eq!(style.background, Color::rgba(255, 255, 0, 255));
        assert_eq!(style.borders.colors, [Color::rgba(255, 0, 255, 255); 4]);
        assert!(!tree.animated);
    }

    #[component]
    fn MaxWidthReflowSpecimen() -> impl IntoElement {
        let max_width = signal(100.0_f32);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_layout_panel(
                    LayoutPanelSettings::new().layout(
                        UniformGridLayout::new()
                            .min_item_width(100.0_f32)
                            .min_item_height(50.0_f32),
                    ),
                    |panel| {
                        panel
                            .child(flexible("mw0"))
                            .child(flexible("mw1"))
                            .child(flexible("mw2"))
                    },
                )
                .label("mw-panel")
                .max_w(move || px(max_width.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Relax max width")
                    .on_press(move || max_width.set(400.0_f32)),
            )
    }

    #[test]
    fn relaxing_max_width_reflows_the_auto_sized_layout_panel() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<MaxWidthReflowSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Clamped to 100 DIP wide: one item per line, three lines tall.
        assert_frame(&tree, "mw-panel", (0.0, 0.0, 100.0, 150.0));
        assert_frame(&tree, "mw0", (0.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "mw1", (0.0, 50.0, 100.0, 50.0));
        assert_frame(&tree, "mw2", (0.0, 100.0, 100.0, 50.0));
        assert!(!tree.animated);

        let relax = tree.id("Relax max width");
        assert!(core.component_event(relax, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // Natural extent is 300 × 50; the panel reflows into one row.
        assert_frame(&tree, "mw-panel", (0.0, 0.0, 300.0, 50.0));
        assert_frame(&tree, "mw0", (0.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "mw1", (100.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "mw2", (200.0, 0.0, 100.0, 50.0));
        assert!(!tree.animated);
    }

    #[component]
    fn MaxHeightReflowSpecimen() -> impl IntoElement {
        let max_height = signal(100.0_f32);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_layout_panel(
                    LayoutPanelSettings::new().layout(StackLayout::new()),
                    |panel| {
                        panel
                            .child(view().label("mh0").h(px(50.0_f32)))
                            .child(view().label("mh1").h(px(50.0_f32)))
                            .child(view().label("mh2").h(px(50.0_f32)))
                    },
                )
                .label("mh-panel")
                .w(px(100.0_f32))
                .max_h(move || px(max_height.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Relax max height")
                    .on_press(move || max_height.set(200.0_f32)),
            )
    }

    #[test]
    fn relaxing_max_height_grows_the_auto_sized_layout_panel() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<MaxHeightReflowSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "mh-panel", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "mh0", (0.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "mh1", (0.0, 50.0, 100.0, 50.0));
        assert_frame(&tree, "mh2", (0.0, 100.0, 100.0, 50.0));
        assert!(!tree.animated);

        let relax = tree.id("Relax max height");
        assert!(core.component_event(relax, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "mh-panel", (0.0, 0.0, 100.0, 150.0));
        assert_frame(&tree, "mh2", (0.0, 100.0, 100.0, 50.0));
        assert!(!tree.animated);
    }

    struct FirstOnlyLayout;

    impl NonVirtualizingLayout for FirstOnlyLayout {
        fn measure(
            &self,
            context: &mut NonVirtualizingLayoutContext<'_>,
            available_size: Size<f32>,
        ) -> Size<f32> {
            for index in 0..context.children_count() {
                context.measure_child(index, available_size);
            }
            available_size
        }

        fn arrange(
            &self,
            context: &mut NonVirtualizingLayoutContext<'_>,
            final_size: Size<f32>,
        ) -> Size<f32> {
            if context.children_count() > 0 {
                context.arrange_child(0, Bounds::new(Point::new(0.0, 0.0), final_size));
            }
            final_size
        }
    }

    #[component]
    fn UnarrangedSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new().layout(LayoutPanelLayout::new(FirstOnlyLayout)),
            |panel| {
                panel
                    .child(flexible("arranged"))
                    .child(flexible("unarranged"))
            },
        )
        .label("unarranged-panel")
        .w(px(100.0_f32))
        .h(px(100.0_f32))
    }

    #[test]
    fn a_child_without_an_arrange_slot_is_not_arranged_and_its_cell_is_hidden() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<UnarrangedSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "arranged", (0.0, 0.0, 100.0, 100.0));
        assert_eq!(
            xywh(&tree.frame("unarranged")),
            (0.0, 0.0, 0.0, 0.0),
            "the unarranged child stays mounted with a zero frame"
        );
        let cell = tree.parent_of(tree.id("unarranged"));
        assert!(tree.style_of(cell).hidden);
        assert!(tree.style_of(cell).overflow_hidden);
        assert!(!tree.animated);
    }

    #[component]
    fn ChildAlignmentSpecimen() -> impl IntoElement {
        fluent_layout_panel(
            LayoutPanelSettings::new().layout(StackLayout::new()),
            |panel| {
                panel
                    .child(
                        view()
                            .label("centered-child")
                            .w(px(40.0_f32))
                            .h(px(40.0_f32))
                            .self_center(),
                    )
                    .child(
                        view()
                            .label("stretched-child")
                            .w(px(40.0_f32))
                            .h(px(40.0_f32)),
                    )
            },
        )
        .label("alignment-panel")
        .w(px(200.0_f32))
        .h(px(200.0_f32))
    }

    #[test]
    fn child_self_alignment_is_preserved_inside_layout_slots() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ChildAlignmentSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Both StackLayout slots are 200 × 40 (the stack does not distribute
        // spare height). The first child aligns itself via CSS self-center;
        // the second relies on WinUI's default Stretch centering.
        assert_frame(&tree, "centered-child", (80.0, 0.0, 40.0, 40.0));
        assert_frame(&tree, "stretched-child", (80.0, 40.0, 40.0, 40.0));
        assert_eq!(
            xywh(&tree.frame_of(tree.parent_of(tree.id("centered-child")))),
            (0.0, 0.0, 200.0, 40.0)
        );
        assert!(!tree.animated);
    }

    #[component]
    fn NullSwitchSpecimen() -> impl IntoElement {
        let has_layout = signal(true);
        let layout: Prop<Option<LayoutPanelLayout>> = computed(move || {
            has_layout
                .get()
                .then(|| LayoutPanelLayout::new(StackLayout::new()))
        })
        .into();
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_layout_panel(LayoutPanelSettings::new().layout_prop(layout), |panel| {
                    panel
                        .child(flexible("null-a").h(px(100.0_f32)))
                        .child(flexible("null-b").h(px(100.0_f32)))
                })
                .label("null-panel")
                .w(px(200.0_f32))
                .h(px(100.0_f32)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Clear layout")
                    .on_press(move || has_layout.set(!has_layout.get_untracked())),
            )
    }

    #[test]
    fn clearing_and_restoring_the_layout_reacts_without_animation() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<NullSwitchSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "null-a", (0.0, 0.0, 200.0, 100.0));
        assert_frame(&tree, "null-b", (0.0, 100.0, 200.0, 100.0));
        assert!(!tree.animated);

        let clear = tree.id("Clear layout");
        assert!(core.component_event(clear, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // With a null layout both children occupy the full inner rectangle.
        assert_frame(&tree, "null-a", (0.0, 0.0, 200.0, 100.0));
        assert_frame(&tree, "null-b", (0.0, 0.0, 200.0, 100.0));
        assert!(!tree.animated);

        assert!(core.component_event(clear, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "null-a", (0.0, 0.0, 200.0, 100.0));
        assert_frame(&tree, "null-b", (0.0, 100.0, 200.0, 100.0));
        assert!(!tree.animated);
    }

    #[component]
    fn EmptyLayoutSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_layout_panel(
                    LayoutPanelSettings::new().layout(StackLayout::new().spacing(8.0_f32)),
                    |panel| panel,
                )
                .label("empty-stack"),
            )
            .child(
                fluent_layout_panel(
                    LayoutPanelSettings::new().layout(
                        UniformGridLayout::new()
                            .min_item_width(100.0_f32)
                            .min_item_height(50.0_f32),
                    ),
                    |panel| panel,
                )
                .label("empty-uniform"),
            )
    }

    #[test]
    fn empty_layouts_report_zero_extent() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<EmptyLayoutSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "empty-stack", (0.0, 0.0, 0.0, 0.0));
        assert_frame(&tree, "empty-uniform", (0.0, 0.0, 0.0, 0.0));
        assert!(!tree.animated);
    }

    #[component]
    fn RtlSpecimen() -> impl IntoElement {
        view()
            .direction(LayoutDirection::Rtl)
            .w(px(300.0_f32))
            .h(px(300.0_f32))
            .child(
                fluent_layout_panel(
                    LayoutPanelSettings::new()
                        .layout(StackLayout::new().horizontal().spacing(8.0_f32)),
                    |panel| {
                        panel
                            .child(small_block("rtl-0"))
                            .child(small_block("rtl-1"))
                    },
                )
                .label("rtl-panel")
                .w(px(300.0_f32))
                .h(px(100.0_f32)),
            )
    }

    #[test]
    fn right_to_left_layout_keeps_physical_slots() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<RtlSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // WinUI's LayoutPanel and StackLayout do not mirror for RTL; slots stay
        // at physical left/top positions and the cross axis stretches to 100.
        assert_frame(&tree, "rtl-panel", (0.0, 0.0, 300.0, 100.0));
        assert_frame(&tree, "rtl-0", (0.0, 30.0, 40.0, 40.0));
        assert_frame(&tree, "rtl-1", (48.0, 30.0, 40.0, 40.0));
        assert!(!tree.animated);
    }

    #[component]
    fn DynamicChildHeightSpecimen() -> impl IntoElement {
        let height = signal(20.0_f32);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_layout_panel(
                    LayoutPanelSettings::new().layout(StackLayout::new()),
                    |panel| {
                        panel
                            .child(view().label("dynamic-first").h(move || px(height.get())))
                            .child(view().label("dynamic-second").h(px(40.0_f32)))
                    },
                )
                .label("dynamic-panel")
                .w(px(200.0_f32))
                .h(px(200.0_f32)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Grow first child")
                    .on_press(move || height.set(80.0_f32)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Shrink first child")
                    .on_press(move || height.set(20.0_f32)),
            )
    }

    #[test]
    fn a_child_size_change_remeasures_and_moves_later_slots() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<DynamicChildHeightSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "dynamic-first", (0.0, 0.0, 200.0, 20.0));
        assert_frame(&tree, "dynamic-second", (0.0, 20.0, 200.0, 40.0));
        assert!(!tree.animated);

        let grow = tree.id("Grow first child");
        assert!(core.component_event(grow, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "dynamic-first", (0.0, 0.0, 200.0, 80.0));
        assert_frame(&tree, "dynamic-second", (0.0, 80.0, 200.0, 40.0));
        assert!(!tree.animated);

        let shrink = tree.id("Shrink first child");
        assert!(core.component_event(shrink, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "dynamic-first", (0.0, 0.0, 200.0, 20.0));
        assert_frame(&tree, "dynamic-second", (0.0, 20.0, 200.0, 40.0));
        assert!(!tree.animated);
    }

    thread_local! {
        static KEPT_CHILD_LAYOUT_CALLS: Cell<u32> = const { Cell::new(0) };
        static KEPT_CHILD_NODE: Cell<Option<u32>> = const { Cell::new(None) };
    }

    #[component]
    fn PreservedRefSpecimen() -> impl IntoElement {
        KEPT_CHILD_LAYOUT_CALLS.with(|calls| calls.set(0));
        KEPT_CHILD_NODE.with(|node| node.set(None));
        view().flex_col().items_start().child(
            fluent_layout_panel(
                LayoutPanelSettings::new().layout(StackLayout::new().spacing(4.0_f32)),
                |panel| {
                    let child_ref = element_ref();
                    panel
                        .child(
                            view()
                                .label("kept")
                                .w(px(40.0_f32))
                                .h(px(20.0_f32))
                                .element_ref(&child_ref)
                                .on_layout(move |_: &Bounds<Points>| {
                                    KEPT_CHILD_LAYOUT_CALLS
                                        .with(|calls| calls.set(calls.get() + 1));
                                    KEPT_CHILD_NODE.with(|node| node.set(child_ref.node()));
                                }),
                        )
                        .child(view().label("neighbor").w(px(40.0_f32)).h(px(20.0_f32)))
                },
            )
            .label("refs-panel")
            .w(px(100.0_f32)),
        )
    }

    #[test]
    fn child_element_refs_and_layout_listeners_are_preserved() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<PreservedRefSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        let kept_id = tree.id("kept");
        assert_eq!(KEPT_CHILD_NODE.with(Cell::get), Some(kept_id));
        assert!(KEPT_CHILD_LAYOUT_CALLS.with(Cell::get) > 0);

        assert_frame(&tree, "refs-panel", (0.0, 0.0, 100.0, 44.0));
        assert_frame(&tree, "kept", (30.0, 0.0, 40.0, 20.0));
        assert_frame(&tree, "neighbor", (30.0, 24.0, 40.0, 20.0));
        assert!(!tree.animated);
    }
}
