//! WinUI's `VariableSizedWrapGrid`: wraps children into lines of fixed-size
//! tiles where individual children may span several rows and columns.
//!
//! `VariableSizedWrapGrid` is a `Panel`, not a `Control`: plain WinUI
//! `VariableSizedWrapGrid` has no template, visual states, focus handling or
//! animation of its own. Its only own visual property is
//! `Panel.Background` (null by default). It measures children against an
//! item size (`ItemWidth` / `ItemHeight`, or the first child's desired size
//! when unset), fills a sparse occupancy map using the attached
//! `VariableSizedWrapGrid.RowSpan` / `VariableSizedWrapGrid.ColumnSpan`
//! values, and arranges each child into the rectangle its tile occupies.
//! Children default to WinUI's `Stretch` alignment and are centered in a
//! larger slot when they keep a smaller explicit size.
//!
//! The placement follows Microsoft's implementation (`VariableSizedWrapGrid`
//! `Partial.cpp` and `OccupancyMap.cpp`, commit `144a053`) including its
//! quirks: the occupancy scan, the maximum-rows-or-columns clamp, the
//! force-clip avoidance for oversized tiles at the start of a line, and the
//! alignment computation that always uses the horizontal count for the
//! width offset and the vertical count for the height offset.
//!
//! NSH's layout is CSS/Taffy based and does not expose a measure/arrange
//! override. This module measures the first child in an out-of-flow cell,
//! observes the root's laid-out frame and each child's frame inside its cell
//! through `watch_measure`, and applies the computed tile rectangles to
//! absolute cells over a hidden in-flow sizer. The sizer reports the computed
//! desired size like WinUI's `MeasureOverride`, so the panel takes its
//! desired size when auto-sized and keeps its slot when constrained.
//!
//! ```ignore
//! use fluent_nsh::controls::{VariableSizedWrapGridSettings, fluent_variable_sized_wrap_grid};
//!
//! let panel = fluent_variable_sized_wrap_grid(
//!     VariableSizedWrapGridSettings::new()
//!         .item_width(44.0_f32)
//!         .item_height(44.0_f32)
//!         .maximum_rows_or_columns(3_i32),
//!     |grid| {
//!         grid.child(first)
//!             .child_with_spans(2_i32, 1_i32, tall)
//!             .child_with_spans(1_i32, 2_i32, wide)
//!     },
//! )
//! .w(px(400.0));
//! ```

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use nsh_core::element::{
    AnyElement, Element, ElementRef, Style, Styled, element_ref, watch_measure,
};
use nsh_core::prelude::*;
use nsh_core::{PropertyValue, StyleKey, StyleValue};

/// Upstream extent of WinUI's `VariableSizedWrapGrid` attached spans is a
/// 32-bit `INT`. NSH's occupancy map is sparse, but filling a tile still
/// visits its cells, so spans are capped to keep pathological values from
/// turning layout into an unbounded loop.
const MAX_SPAN: i32 = 1024;

/// Layout rounding tolerance, in DIPs, when deciding whether an axis of the
/// laid-out slot took the size reported by the sizer or was constrained by
/// its parent or an explicit size.
const LAYOUT_TOLERANCE: f32 = 1.0;

/// Distance, in DIPs, under which a child's observed origin counts as the
/// CSS start position (no alignment applied by the child itself).
const START_EPSILON: f32 = 0.01;

/// Wrapping direction of a [`fluent_variable_sized_wrap_grid`], matching
/// WinUI's `Orientation`. The default is [`Vertical`](Self::Vertical).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VariableSizedWrapGridOrientation {
    /// Children fill lines top to bottom, wrapping to the next column
    /// (`Orientation.Vertical`, the default).
    #[default]
    Vertical,
    /// Children fill lines left to right, wrapping to the next row
    /// (`Orientation.Horizontal`).
    Horizontal,
}

/// Horizontal alignment of the grid lines, matching WinUI's
/// `HorizontalChildrenAlignment`. The default is [`Left`](Self::Left).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HorizontalChildrenAlignment {
    /// Lines start at the left edge (the default).
    #[default]
    Left,
    /// Lines are centered in the available width.
    Center,
    /// Lines end at the right edge.
    Right,
    /// Extra width is distributed between the lines.
    Stretch,
}

/// Vertical alignment of the grid lines, matching WinUI's
/// `VerticalChildrenAlignment`. The default is [`Top`](Self::Top).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum VerticalChildrenAlignment {
    /// Lines start at the top edge (the default).
    #[default]
    Top,
    /// Lines are centered in the available height.
    Center,
    /// Lines end at the bottom edge.
    Bottom,
    /// Extra height is distributed between the lines.
    Stretch,
}

/// Layout and appearance settings of a [`fluent_variable_sized_wrap_grid`].
///
/// Every property is reactive and follows signals, memos and appearance
/// changes.
#[derive(Clone, Debug)]
pub struct VariableSizedWrapGridSettings {
    /// `Orientation` (default [`VariableSizedWrapGridOrientation::Vertical`]).
    /// Reactive.
    pub orientation: Prop<VariableSizedWrapGridOrientation>,
    /// `ItemWidth` in DIPs; `NaN` (the default) takes the first child's
    /// desired width. Negative finite values are treated as `0`; non-finite
    /// non-`NaN` values behave like `NaN` (auto). Reactive.
    pub item_width: Prop<f32>,
    /// `ItemHeight` in DIPs; `NaN` (the default) takes the first child's
    /// desired height. Sanitized like [`item_width`](Self::item_width).
    /// Reactive.
    pub item_height: Prop<f32>,
    /// `HorizontalChildrenAlignment` (default `Left`). Reactive.
    pub horizontal_children_alignment: Prop<HorizontalChildrenAlignment>,
    /// `VerticalChildrenAlignment` (default `Top`). Reactive.
    pub vertical_children_alignment: Prop<VerticalChildrenAlignment>,
    /// `MaximumRowsOrColumns` (default `-1`). Only values greater than zero
    /// limit the number of tiles per line, like WinUI. Reactive.
    pub maximum_rows_or_columns: Prop<i32>,
    /// `Panel.Background`; `None` paints nothing, like the null default.
    /// Reactive.
    pub background: Option<Prop<AdaptiveColor>>,
}

impl Default for VariableSizedWrapGridSettings {
    fn default() -> Self {
        Self {
            orientation: Prop::from(VariableSizedWrapGridOrientation::Vertical),
            item_width: Prop::from(f32::NAN),
            item_height: Prop::from(f32::NAN),
            horizontal_children_alignment: Prop::from(HorizontalChildrenAlignment::Left),
            vertical_children_alignment: Prop::from(VerticalChildrenAlignment::Top),
            maximum_rows_or_columns: Prop::from(-1_i32),
            background: None,
        }
    }
}

impl VariableSizedWrapGridSettings {
    /// The default settings: vertical, automatic item size from the first
    /// child, left/top aligned lines, no line limit and no background.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `Orientation`. Reactive.
    pub fn orientation(
        mut self,
        orientation: impl Into<Prop<VariableSizedWrapGridOrientation>>,
    ) -> Self {
        self.orientation = orientation.into();
        self
    }

    /// Sets `Orientation` to `Horizontal`.
    pub fn horizontal(self) -> Self {
        self.orientation(VariableSizedWrapGridOrientation::Horizontal)
    }

    /// Sets `Orientation` to `Vertical`.
    pub fn vertical(self) -> Self {
        self.orientation(VariableSizedWrapGridOrientation::Vertical)
    }

    /// Sets `ItemWidth` in DIPs (`NaN` means auto). Reactive.
    pub fn item_width(mut self, width: impl Into<Prop<f32>>) -> Self {
        self.item_width = width.into();
        self
    }

    /// Sets `ItemHeight` in DIPs (`NaN` means auto). Reactive.
    pub fn item_height(mut self, height: impl Into<Prop<f32>>) -> Self {
        self.item_height = height.into();
        self
    }

    /// Sets `HorizontalChildrenAlignment`. Reactive.
    pub fn horizontal_children_alignment(
        mut self,
        alignment: impl Into<Prop<HorizontalChildrenAlignment>>,
    ) -> Self {
        self.horizontal_children_alignment = alignment.into();
        self
    }

    /// Sets `VerticalChildrenAlignment`. Reactive.
    pub fn vertical_children_alignment(
        mut self,
        alignment: impl Into<Prop<VerticalChildrenAlignment>>,
    ) -> Self {
        self.vertical_children_alignment = alignment.into();
        self
    }

    /// Sets `MaximumRowsOrColumns` (only values greater than zero limit the
    /// line, like WinUI). Reactive.
    pub fn maximum_rows_or_columns(mut self, maximum: impl Into<Prop<i32>>) -> Self {
        self.maximum_rows_or_columns = maximum.into();
        self
    }

    /// Sets `Background`. Reactive.
    pub fn background(mut self, color: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.background = Some(color.into());
        self
    }
}

/// One child of a [`fluent_variable_sized_wrap_grid`] with its attached
/// `RowSpan` / `ColumnSpan`.
struct VariableSizedWrapGridChild {
    element: AnyElement,
    element_ref: ElementRef,
    row_span: Prop<i32>,
    column_span: Prop<i32>,
    offset_x: Signal<f32>,
    offset_y: Signal<f32>,
    applied_offset_x: Rc<Cell<f32>>,
    applied_offset_y: Rc<Cell<f32>>,
}

/// The child list of a [`fluent_variable_sized_wrap_grid`], with WinUI's
/// attached `VariableSizedWrapGrid.RowSpan` / `ColumnSpan`.
#[derive(Default)]
pub struct VariableSizedWrapGridBuilder {
    children: Vec<VariableSizedWrapGridChild>,
}

impl VariableSizedWrapGridBuilder {
    /// An empty child list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a child spanning one row and one column.
    pub fn child<E>(self, child: E) -> Self
    where
        E: Element + Styled,
    {
        self.child_with_spans(1_i32, 1_i32, child)
    }

    /// Adds a child with attached `RowSpan` and `ColumnSpan`.
    ///
    /// Both spans are reactive and follow signals or memos. Values no
    /// greater than zero become `1`, like WinUI's `GetRowAndColumnSpan`;
    /// values above 1024 are capped to keep layout bounded.
    ///
    /// WinUI's default child alignment is `Stretch`: a child with an
    /// explicit size smaller than its tile is centered in the tile, and one
    /// larger than its tile stays at the start and is clipped. NSH keeps a
    /// child's own `.self_center()` / `.self_end()` alignment when it moves
    /// the child away from the start; `.self_start()` is indistinguishable
    /// from the default and is centered like it.
    pub fn child_with_spans<E>(
        mut self,
        row_span: impl Into<Prop<i32>>,
        column_span: impl Into<Prop<i32>>,
        child: E,
    ) -> Self
    where
        E: Element + Styled,
    {
        let handle = element_ref();
        let offset_x = signal(0.0_f32);
        let offset_y = signal(0.0_f32);
        let applied_offset_x = Rc::new(Cell::new(0.0_f32));
        let applied_offset_y = Rc::new(Cell::new(0.0_f32));
        let applied_x = applied_offset_x.clone();
        let applied_y = applied_offset_y.clone();
        let placed = child
            .element_ref(&handle)
            .relative()
            // The panel owns the child's position inside its cell. The
            // offsets reproduce WinUI's `ComputeAlignmentOffset` for the
            // default `Stretch` alignment (and any child alignment NSH
            // already applied is kept).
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
        self.children.push(VariableSizedWrapGridChild {
            element: placed.into_element(),
            element_ref: handle,
            row_span: row_span.into(),
            column_span: column_span.into(),
            offset_x,
            offset_y,
            applied_offset_x,
            applied_offset_y,
        });
        self
    }
}

/// WinUI's `VariableSizedWrapGrid`: a panel that wraps fixed-size tiles and
/// lets children span several rows or columns.
///
/// `children` adds them in declaration order through a
/// [`VariableSizedWrapGridBuilder`]. `VariableSizedWrapGrid` has no focus,
/// keyboard handling, template or animation of its own: interactive children
/// keep their own behaviour, hit testing and accessibility. Changes to
/// orientation, item size, spans, alignment, line limit and background apply
/// immediately.
///
/// The panel reports its occupancy grid's extent as its desired size, using
/// WinUI's formula (tile sizes plus the alignment spacing of the chosen
/// `HorizontalChildrenAlignment` / `VerticalChildrenAlignment`). Overflowing
/// children are clipped to their tile and to the panel bounds, matching
/// WinUI's layout clip. Children that do not fit into the occupancy map (or
/// fall past a size-limiting `MaximumRowsOrColumns`) are not arranged and
/// are hidden.
///
/// ```ignore
/// use fluent_nsh::controls::{
///     VariableSizedWrapGridSettings, fluent_variable_sized_wrap_grid,
/// };
///
/// let panel = fluent_variable_sized_wrap_grid(
///     VariableSizedWrapGridSettings::new()
///         .item_width(44.0_f32)
///         .item_height(44.0_f32)
///         .maximum_rows_or_columns(3_i32),
///     |grid| {
///         grid.child(view().w(px(44.0)).h(px(44.0)))
///             .child_with_spans(2_i32, 1_i32, view().h(px(80.0)))
///             .child_with_spans(1_i32, 2_i32, view().w(px(80.0)))
///     },
/// )
/// .w(px(400.0));
/// ```
pub fn fluent_variable_sized_wrap_grid(
    settings: VariableSizedWrapGridSettings,
    children: impl FnOnce(VariableSizedWrapGridBuilder) -> VariableSizedWrapGridBuilder,
) -> impl Styled + Accessible {
    let VariableSizedWrapGridSettings {
        orientation,
        item_width,
        item_height,
        horizontal_children_alignment,
        vertical_children_alignment,
        maximum_rows_or_columns,
        background,
    } = settings;
    let builder = children(VariableSizedWrapGridBuilder::new());
    let entries = builder.children;
    let count = entries.len();

    let root_ref = element_ref();
    let frame = signal(Size {
        width: px(0.0),
        height: px(0.0),
    });
    let state = Rc::new(RefCell::new(LayoutState::default()));

    // The sizer dimensions the style bindings last applied, for the next
    // layout pass (same snapshotting pattern as Viewbox).
    let applied_sizer_width = Rc::new(Cell::new(0.0_f32));
    let applied_sizer_height = Rc::new(Cell::new(0.0_f32));
    let observed_sizer_width = Rc::new(Cell::new(0.0_f32));
    let observed_sizer_height = Rc::new(Cell::new(0.0_f32));

    let sizer_width = signal(0.0_f32);
    let sizer_height = signal(0.0_f32);

    let mut spans = Vec::with_capacity(count);
    let mut refs = Vec::with_capacity(count);
    let mut applied_offsets = Vec::with_capacity(count);
    let mut observed_offsets = Vec::with_capacity(count);
    let mut child_signals = Vec::with_capacity(count);
    for entry in &entries {
        spans.push((entry.row_span, entry.column_span));
        refs.push(entry.element_ref);
        applied_offsets.push((
            entry.applied_offset_x.clone(),
            entry.applied_offset_y.clone(),
        ));
        observed_offsets.push((Rc::new(Cell::new(0.0_f32)), Rc::new(Cell::new(0.0_f32))));
        child_signals.push(ChildSignals {
            observed_frame: signal(Bounds::default()),
            cell_left: signal(0.0_f32),
            cell_top: signal(0.0_f32),
            cell_width: signal(CellWidth::Px(0.0)),
            cell_height: signal(CellHeight::Px(0.0)),
            cell_max_width: signal(None),
            cell_max_height: signal(None),
            cell_shown: signal(false),
            offset_x: entry.offset_x,
            offset_y: entry.offset_y,
        });
    }

    // The root watch snapshots the sizer values applied for the layout pass
    // that produced this round's frames, before any watch in the round can
    // trigger an effect that applies new ones. Registered before the child
    // watches so it runs first.
    let snapshot_sizer_width = observed_sizer_width.clone();
    let snapshot_sizer_height = observed_sizer_height.clone();
    let applied_sizer_width_watch = applied_sizer_width.clone();
    let applied_sizer_height_watch = applied_sizer_height.clone();
    watch_measure(
        move || root_ref.node(),
        move |measurement: &Measurement, _root: Size<Points>| {
            snapshot_sizer_width.set(applied_sizer_width_watch.get());
            snapshot_sizer_height.set(applied_sizer_height_watch.get());
            let size = measurement.frame.size;
            if frame.get_untracked() != size {
                frame.set(size);
            }
        },
    );

    for (index, handle) in refs.into_iter().enumerate() {
        let observed = child_signals[index].observed_frame;
        let applied_x_watch = applied_offsets[index].0.clone();
        let applied_y_watch = applied_offsets[index].1.clone();
        let observed_x_watch = observed_offsets[index].0.clone();
        let observed_y_watch = observed_offsets[index].1.clone();
        watch_measure(
            move || handle.node(),
            move |measurement: &Measurement, _root: Size<Points>| {
                // The offset applied to the child style that produced this
                // frame; captured before setting the signal can trigger an
                // effect that changes it.
                observed_x_watch.set(applied_x_watch.get());
                observed_y_watch.set(applied_y_watch.get());
                let frame = measurement.frame;
                if observed.get_untracked() != frame {
                    observed.set(frame);
                }
            },
        );
    }

    let effect_frame = frame;
    let effect_observed_sizer_width = observed_sizer_width.clone();
    let effect_observed_sizer_height = observed_sizer_height.clone();
    let effect_state = state.clone();
    let effect_signals = child_signals.clone();
    let effect_spans = spans.clone();
    let effect_observed_offsets = observed_offsets.clone();
    let effect_orientation = orientation;
    let effect_item_width = item_width;
    let effect_item_height = item_height;
    let effect_horizontal_alignment = horizontal_children_alignment;
    let effect_vertical_alignment = vertical_children_alignment;
    let effect_maximum = maximum_rows_or_columns;
    effect(move || {
        let observed_root = size_of_points(effect_frame.get());
        let applied_sizer = Size {
            width: effect_observed_sizer_width.get(),
            height: effect_observed_sizer_height.get(),
        };
        let (width_constrained, height_constrained) = {
            let mut state = effect_state.borrow_mut();
            if (observed_root.width - applied_sizer.width).abs() > LAYOUT_TOLERANCE {
                state.width_constrained = true;
            }
            if (observed_root.height - applied_sizer.height).abs() > LAYOUT_TOLERANCE {
                state.height_constrained = true;
            }
            (state.width_constrained, state.height_constrained)
        };
        let available = Size {
            width: if width_constrained {
                observed_root.width
            } else {
                f32::INFINITY
            },
            height: if height_constrained {
                observed_root.height
            } else {
                f32::INFINITY
            },
        };

        let orientation = effect_orientation.get();
        let item_width = effect_item_width.get();
        let item_height = effect_item_height.get();
        let horizontal_alignment = effect_horizontal_alignment.get();
        let vertical_alignment = effect_vertical_alignment.get();
        let maximum_rows_or_columns = effect_maximum.get();
        let spans: Vec<(i32, i32)> = effect_spans
            .iter()
            .map(|(row_span, column_span)| (row_span.get(), column_span.get()))
            .collect();
        let observed_frames: Vec<Bounds<Points>> = effect_signals
            .iter()
            .map(|signals| signals.observed_frame.get())
            .collect();
        let first_desired = observed_frames
            .first()
            .map(|frame| size_of_points(frame.size))
            .unwrap_or(Size {
                width: 0.0,
                height: 0.0,
            });
        let request = LayoutRequest {
            orientation,
            item_width,
            item_height,
            maximum_rows_or_columns,
            horizontal_alignment,
            vertical_alignment,
            available,
            spans: &spans,
            first_desired,
            final_size: observed_root,
        };
        let layout = compute_layout(&request);

        // On a constrained axis the sizer reports the panel's natural
        // (unbounded) desired size rather than the size clamped to the current
        // slot. An auto-sized panel whose external limit relaxes (MaxWidth
        // growing, a wider parent) then grows with its content and re-runs
        // this effect instead of staying at the old constrained size. The
        // layout above still arranges against the current slot.
        let natural_width = if width_constrained {
            compute_layout(&LayoutRequest {
                available: Size {
                    width: f32::INFINITY,
                    height: available.height,
                },
                ..request
            })
            .desired
            .width
        } else {
            layout.desired.width
        };
        let natural_height = if height_constrained {
            compute_layout(&LayoutRequest {
                available: Size {
                    width: available.width,
                    height: f32::INFINITY,
                },
                ..request
            })
            .desired
            .height
        } else {
            layout.desired.height
        };
        let desired_width = non_negative(natural_width);
        let desired_height = non_negative(natural_height);
        if sizer_width.get_untracked() != desired_width {
            sizer_width.set(desired_width);
        }
        if sizer_height.get_untracked() != desired_height {
            sizer_height.set(desired_height);
        }

        let fixed_width = fixed_item(item_width);
        let fixed_height = fixed_item(item_height);
        let snap = |value: f32| round_to_nearest_pixel(px(value)).0;

        for (index, signals) in effect_signals.iter().enumerate() {
            let update = if let Some(rect) = layout.slots.get(index).copied().flatten() {
                let observed = observed_frames[index];
                let ink_width = content_length(observed.size.width.0);
                let ink_height = content_length(observed.size.height.0);
                let first_child = index == 0;
                // The first child's auto axes size the cell to the child's
                // natural size (WinUI measures it with the available size, not
                // with the tile size times its span).
                let auto_width = first_child && fixed_width.is_none();
                let auto_height = first_child && fixed_height.is_none();
                let cell_width_for_offset = if auto_width { ink_width } else { rect.width };
                let cell_height_for_offset = if auto_height { ink_height } else { rect.height };
                let span_offset_x = if auto_width {
                    ((rect.width - cell_width_for_offset) / 2.0).max(0.0)
                } else {
                    0.0
                };
                let span_offset_y = if auto_height {
                    ((rect.height - cell_height_for_offset) / 2.0).max(0.0)
                } else {
                    0.0
                };
                let cell_left = snap(rect.x + span_offset_x);
                let cell_top = snap(rect.y + span_offset_y);
                let cell_width = if auto_width {
                    CellWidth::MaxContent
                } else {
                    CellWidth::Px(non_negative(rect.width))
                };
                let cell_height = if auto_height {
                    CellHeight::Auto
                } else {
                    CellHeight::Px(non_negative(rect.height))
                };
                let cell_max_width = if auto_width && available.width.is_finite() {
                    Some(non_negative(available.width))
                } else {
                    None
                };
                let cell_max_height = if auto_height && available.height.is_finite() {
                    Some(non_negative(available.height))
                } else {
                    None
                };
                let observed_offset = &effect_observed_offsets[index];
                let css_origin_x = observed.origin.x.0 - observed_offset.0.get();
                let css_origin_y = observed.origin.y.0 - observed_offset.1.get();
                let offset_x = if css_origin_x.abs() <= START_EPSILON {
                    centered_offset(if auto_width { ink_width } else { rect.width }, ink_width)
                } else {
                    0.0
                };
                let offset_y = if css_origin_y.abs() <= START_EPSILON {
                    centered_offset(
                        if auto_height { ink_height } else { rect.height },
                        ink_height,
                    )
                } else {
                    0.0
                };
                (
                    cell_left,
                    cell_top,
                    cell_width,
                    cell_height,
                    cell_max_width,
                    cell_max_height,
                    true,
                    offset_x,
                    offset_y,
                )
            } else {
                (
                    0.0,
                    0.0,
                    CellWidth::Px(0.0),
                    CellHeight::Px(0.0),
                    None,
                    None,
                    false,
                    0.0,
                    0.0,
                )
            };
            let (
                cell_left,
                cell_top,
                cell_width,
                cell_height,
                cell_max_width,
                cell_max_height,
                shown,
                offset_x,
                offset_y,
            ) = update;
            if signals.cell_left.get_untracked() != cell_left {
                signals.cell_left.set(cell_left);
            }
            if signals.cell_top.get_untracked() != cell_top {
                signals.cell_top.set(cell_top);
            }
            if signals.cell_width.get_untracked() != cell_width {
                signals.cell_width.set(cell_width);
            }
            if signals.cell_height.get_untracked() != cell_height {
                signals.cell_height.set(cell_height);
            }
            if signals.cell_max_width.get_untracked() != cell_max_width {
                signals.cell_max_width.set(cell_max_width);
            }
            if signals.cell_max_height.get_untracked() != cell_max_height {
                signals.cell_max_height.set(cell_max_height);
            }
            if signals.cell_shown.get_untracked() != shown {
                signals.cell_shown.set(shown);
            }
            if signals.offset_x.get_untracked() != offset_x {
                signals.offset_x.set(offset_x);
            }
            if signals.offset_y.get_untracked() != offset_y {
                signals.offset_y.set(offset_y);
            }
        }
    });

    // In-flow sizer: reports the occupancy grid's desired size so the panel
    // takes it when auto-sized, while a constrained axis keeps the slot the
    // parent or the caller's style gave the root. Hidden: laid out, not
    // painted, hit or announced.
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

    // Out-of-flow cells: one absolute, clipped grid cell per child, placed at
    // the tile rectangle WinUI's ArrangeOverride produces. The child sits in
    // a single `1fr × 1fr` track so an auto-sized child stretches to the tile
    // and a sized child starts at the tile's top-left; the watched child
    // frame then reproduces WinUI's centered `Stretch` offset.
    let mut cells = Vec::with_capacity(count);
    for (index, entry) in entries.into_iter().enumerate() {
        let signals = child_signals[index];
        let cell = view()
            .absolute()
            .left(move || px(signals.cell_left.get()))
            .top(move || px(signals.cell_top.get()))
            .grid()
            .grid_template_columns("1fr")
            .grid_template_rows("1fr")
            .overflow_hidden()
            .state_inline_style(move || cell_inline_style(signals))
            .child(entry.element);
        cells.push(cell.into_element());
    }

    let mut root = view()
        .relative()
        .flex_none()
        .overflow_hidden()
        .element_ref(&root_ref)
        .child(sizer)
        .children(cells);
    if let Some(background) = background {
        root = root.bg(move || background.get());
    }
    root
}

/// Signals the effect drives for one child's cell and ink offset.
#[derive(Clone, Copy)]
struct ChildSignals {
    observed_frame: Signal<Bounds<Points>>,
    cell_left: Signal<f32>,
    cell_top: Signal<f32>,
    cell_width: Signal<CellWidth>,
    cell_height: Signal<CellHeight>,
    cell_max_width: Signal<Option<f32>>,
    cell_max_height: Signal<Option<f32>>,
    cell_shown: Signal<bool>,
    offset_x: Signal<f32>,
    offset_y: Signal<f32>,
}

/// The cell's inline tracking state; only the first child's auto axes ever
/// use `MaxContent` / `Auto`.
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

/// Tracks how the measured root slot relates to the sizer reported to the
/// parent.
#[derive(Default)]
struct LayoutState {
    width_constrained: bool,
    height_constrained: bool,
}

fn size_of_points(size: Size<Points>) -> Size<f32> {
    Size {
        width: size.width.0,
        height: size.height.0,
    }
}

/// Inline style of a tile cell: shown/hidden plus the cell's box. `Width`,
/// `Height`, `MaxWidth` and `MaxHeight` are all written every time so a
/// signal change always replaces the previous value; `Null` resets a maximum
/// to CSS's `none`.
fn cell_inline_style(signals: ChildSignals) -> Style {
    let mut style = Style::default();
    let display = if signals.cell_shown.get() {
        "grid"
    } else {
        "none"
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

/// Finite non-negative length; invalid or negative values rest at `0`.
fn non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Finite non-negative content length from an observed frame.
fn content_length(value: f32) -> f32 {
    non_negative(value)
}

/// `ItemWidth` / `ItemHeight` as WinUI interprets them: `NaN` is automatic
/// (first child's desired size), a finite value is fixed and clamped to at
/// least zero, and non-finite non-`NaN` values behave like automatic.
fn fixed_item(value: f32) -> Option<f32> {
    if value.is_nan() {
        None
    } else if value.is_finite() {
        Some(value.max(0.0))
    } else {
        None
    }
}

/// Available length; `NaN` behaves like unbounded space and negative values
/// like zero.
fn sanitize_available(value: f32) -> f32 {
    if value.is_nan() {
        f32::INFINITY
    } else {
        value.max(0.0)
    }
}

/// Attached span as WinUI's `GetRowAndColumnSpan` reads it: values no
/// greater than zero become `1`; large values are capped for NSH's sparse
/// map.
fn sanitize_span(value: i32) -> u32 {
    if value <= 0 {
        1
    } else {
        (value as u32).min(MAX_SPAN as u32)
    }
}

/// Centered alignment offset of an ink size inside a cell, snapped to
/// device pixels so fractional cell origins do not feed rounding back into
/// the observed ink size; negative offsets (ink larger than cell) become 0.
fn centered_offset(cell: f32, ink: f32) -> f32 {
    let offset = (cell - ink) / 2.0;
    if offset > 0.0 {
        round_to_nearest_pixel(px(offset)).0
    } else {
        0.0
    }
}

// ---------------------------------------------------------------------------
// Pure layout: Microsoft's VariableSizedWrapGrid measure/arrange algorithm.
// ---------------------------------------------------------------------------

/// Shared alignment categories; WinUI's horizontal and vertical enums share
/// these integral values and `WrapGrid::ComputeAlignmentOffsets` relies on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Alignment {
    Start,
    Center,
    End,
    Stretch,
}

impl From<HorizontalChildrenAlignment> for Alignment {
    fn from(value: HorizontalChildrenAlignment) -> Self {
        match value {
            HorizontalChildrenAlignment::Left => Self::Start,
            HorizontalChildrenAlignment::Center => Self::Center,
            HorizontalChildrenAlignment::Right => Self::End,
            HorizontalChildrenAlignment::Stretch => Self::Stretch,
        }
    }
}

impl From<VerticalChildrenAlignment> for Alignment {
    fn from(value: VerticalChildrenAlignment) -> Self {
        match value {
            VerticalChildrenAlignment::Top => Self::Start,
            VerticalChildrenAlignment::Center => Self::Center,
            VerticalChildrenAlignment::Bottom => Self::End,
            VerticalChildrenAlignment::Stretch => Self::Stretch,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SlotRect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

#[derive(Clone, Copy)]
struct LayoutRequest<'a> {
    orientation: VariableSizedWrapGridOrientation,
    item_width: f32,
    item_height: f32,
    maximum_rows_or_columns: i32,
    horizontal_alignment: HorizontalChildrenAlignment,
    vertical_alignment: VerticalChildrenAlignment,
    available: Size<f32>,
    spans: &'a [(i32, i32)],
    first_desired: Size<f32>,
    final_size: Size<f32>,
}

struct ComputedLayout {
    desired: Size<f32>,
    slots: Vec<Option<SlotRect>>,
}

/// Sparse WinUI occupancy map. Cells hold `item index + 1` (0 means free in
/// WinUI, absent here).
struct OccupancyMap {
    max_row: u32,
    max_col: u32,
    cells: HashMap<(u32, u32), u32>,
    current_row: u32,
    current_col: u32,
    locations: Vec<(u32, u32)>,
    element_count: u32,
}

impl OccupancyMap {
    fn new(max_row: u32, max_col: u32, element_count: u32) -> Self {
        Self {
            max_row,
            max_col,
            cells: HashMap::new(),
            current_row: 0,
            current_col: 0,
            locations: Vec::new(),
            element_count,
        }
    }

    /// `FindAndFillNextAvailableRect`: orient the spans, find the next free
    /// rectangle and occupy it. Returns `true` when the map is full.
    fn find_and_fill(
        &mut self,
        row_span: u32,
        column_span: u32,
        value: u32,
        horizontal: bool,
    ) -> bool {
        let (row_span_oriented, column_span_oriented) = if horizontal {
            (column_span, row_span)
        } else {
            (row_span, column_span)
        };
        if self.find_next(row_span_oriented, column_span_oriented) {
            return true;
        }
        self.fill(row_span_oriented, column_span_oriented, value);
        false
    }

    /// `FindNextAvailableRectInternal`. Note that the right-edge shrink of
    /// `column_span` persists for the rest of this search, as upstream.
    fn find_next(&mut self, mut row_span: u32, mut column_span: u32) -> bool {
        if row_span > self.max_row {
            row_span = self.max_row;
        }
        if column_span > self.max_col {
            column_span = self.max_col;
        }
        while self.current_col < self.max_col {
            let mut is_occupied = true;
            if self.current_row == self.max_row {
                self.current_row = 0;
                self.current_col += 1;
            }
            for j in 0..column_span {
                if j + self.current_col >= self.max_col {
                    column_span = self.max_col.saturating_sub(self.current_col);
                    break;
                }
                for i in 0..row_span {
                    is_occupied = true;
                    let row = self.current_row.saturating_add(i);
                    let col = self.current_col.saturating_add(j);
                    if row < self.max_row && col < self.max_col {
                        is_occupied = self.cells.contains_key(&(row, col));
                    }
                    if is_occupied {
                        break;
                    }
                }
                if is_occupied {
                    break;
                }
            }
            if is_occupied {
                self.current_row += 1;
                if self.current_row == self.max_row
                    || (self.current_row as u64 + row_span as u64) > self.max_row as u64
                {
                    self.current_row = 0;
                    self.current_col += 1;
                }
            } else {
                break;
            }
        }
        if self.current_col >= self.max_col || self.current_row >= self.max_row {
            self.current_row = 0;
            self.current_col = 0;
            true
        } else {
            false
        }
    }

    /// `FillCurrentItemRect`: occupy the found rectangle (clipped to the map)
    /// and remember where the item starts.
    fn fill(&mut self, row_span: u32, column_span: u32, value: u32) {
        for column in 0..column_span {
            for row in 0..row_span {
                let row_index = self.current_row.saturating_add(row);
                let column_index = self.current_col.saturating_add(column);
                if column_index < self.max_col && row_index < self.max_row {
                    self.cells.insert((row_index, column_index), value);
                }
            }
        }
        self.locations.push((self.current_row, self.current_col));
        self.current_row = self.current_row.saturating_add(row_span);
        if self.current_row >= self.max_row {
            self.current_row = 0;
            self.current_col += 1;
        }
    }

    /// `GetCurrentItemRect`'s span scan: contiguous cells holding `value`
    /// left/right along the item's row and up/down along its column.
    fn span_at(&self, row: u32, col: u32, value: u32) -> (u32, u32) {
        let mut col_left = col;
        while col_left > 0 && self.cells.get(&(row, col_left - 1)) == Some(&value) {
            col_left -= 1;
        }
        let mut col_right = col;
        while col_right + 1 < self.max_col && self.cells.get(&(row, col_right + 1)) == Some(&value)
        {
            col_right += 1;
        }
        let mut row_top = row;
        while row_top > 0 && self.cells.get(&(row_top - 1, col)) == Some(&value) {
            row_top -= 1;
        }
        let mut row_bottom = row;
        while row_bottom + 1 < self.max_row
            && self.cells.get(&(row_bottom + 1, col)) == Some(&value)
        {
            row_bottom += 1;
        }
        (row_bottom - row_top + 1, col_right - col_left + 1)
    }
}

fn oriented(width: f32, height: f32, horizontal: bool) -> (f32, f32) {
    if horizontal {
        (width, height)
    } else {
        (height, width)
    }
}

/// `WrapGrid::ComputeAlignmentOffsets`.
fn alignment_offsets(
    alignment: Alignment,
    available: f32,
    required: f32,
    total_lines: u32,
) -> (f32, f32) {
    if !available.is_finite() || required.is_nan() {
        // Nothing to align in infinite space; WinUI's `MAX(NaN, 0)` yields 0.
        return (0.0, 0.0);
    }
    let mut starting = 0.0_f32;
    let mut justification = 0.0_f32;
    match alignment {
        Alignment::Center => {
            starting = ((available - required) / 2.0).max(0.0);
        }
        Alignment::End => {
            starting = (available - required).max(0.0);
        }
        Alignment::Stretch => {
            justification = ((available - required) / (total_lines as f32 + 1.0)).max(0.0);
        }
        Alignment::Start => {}
    }
    (starting, justification)
}

/// `VariableSizedWrapGrid::ComputeHorizontalAndVerticalAlignment`.
///
/// Upstream reads `isHorizontal` from the freshly constructed `orientation`
/// local *before* `get_Orientation` fills it in, so the flag is always
/// `false`: the width offset always uses `HorizontalChildrenAlignment` and
/// `line_count`, and the height offset always uses
/// `VerticalChildrenAlignment` and `items_per_line`, even in horizontal
/// orientation where the counts are swapped. Reproduced here.
fn compute_alignment(
    horizontal_alignment: HorizontalChildrenAlignment,
    vertical_alignment: VerticalChildrenAlignment,
    available: Size<f32>,
    item_size: Size<f32>,
    line_count: u32,
    items_per_line: u32,
) -> (Size<f32>, Size<f32>) {
    let (start_x, just_x) = alignment_offsets(
        Alignment::from(horizontal_alignment),
        available.width,
        item_size.width * line_count as f32,
        line_count,
    );
    let (start_y, just_y) = alignment_offsets(
        Alignment::from(vertical_alignment),
        available.height,
        item_size.height * items_per_line as f32,
        items_per_line,
    );
    (
        Size {
            width: start_x,
            height: start_y,
        },
        Size {
            width: just_x,
            height: just_y,
        },
    )
}

/// WinUI's `MeasureOverride` total-size formula.
fn desired_total(
    horizontal: bool,
    item_size: Size<f32>,
    line_count: u32,
    items_per_line: u32,
    start: Size<f32>,
    justification: Size<f32>,
) -> Size<f32> {
    let (direct_item, indirect_item) = oriented(item_size.width, item_size.height, horizontal);
    let (direct_start, indirect_start) = oriented(start.width, start.height, horizontal);
    let (direct_just, indirect_just) =
        oriented(justification.width, justification.height, horizontal);
    let direct = direct_item * items_per_line as f32
        + direct_just * (items_per_line as f32 + 1.0)
        + direct_start * 2.0;
    let indirect = indirect_item * line_count as f32
        + indirect_just * (line_count as f32 + 1.0)
        + indirect_start * 2.0;
    let (width, height) = if horizontal {
        (direct, indirect)
    } else {
        (indirect, direct)
    };
    // FrameworkElement replaces a non-finite desired size (for example an
    // automatic item size in an empty, unconstrained panel) with 0.
    Size {
        width: finite_or_zero(width),
        height: finite_or_zero(height),
    }
}

fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// Measures and arranges a `VariableSizedWrapGrid` exactly as WinUI's
/// `ComputeBounds`, `CalculateOccupancyMap`, `MeasureOverride` and
/// `ArrangeOverride` do.
fn compute_layout(request: &LayoutRequest<'_>) -> ComputedLayout {
    let horizontal = request.orientation == VariableSizedWrapGridOrientation::Horizontal;
    let available = Size {
        width: sanitize_available(request.available.width),
        height: sanitize_available(request.available.height),
    };
    let final_size = Size {
        width: content_length(request.final_size.width),
        height: content_length(request.final_size.height),
    };
    let fixed_width = fixed_item(request.item_width);
    let fixed_height = fixed_item(request.item_height);
    let mut item_width = fixed_width.unwrap_or(available.width);
    let mut item_height = fixed_height.unwrap_or(available.height);
    let child_count = request.spans.len();

    if child_count > 0 {
        // ComputeBounds measures the first child before fixing the item size.
        if fixed_width.is_none() {
            item_width = content_length(request.first_desired.width);
        }
        if fixed_height.is_none() {
            item_height = content_length(request.first_desired.height);
        }
    }
    let item_size = Size {
        width: item_width,
        height: item_height,
    };
    let spans: Vec<(u32, u32)> = request
        .spans
        .iter()
        .map(|&(row_span, column_span)| (sanitize_span(row_span), sanitize_span(column_span)))
        .collect();

    if child_count == 0 {
        let (start, justification) = compute_alignment(
            request.horizontal_alignment,
            request.vertical_alignment,
            available,
            item_size,
            0,
            0,
        );
        let desired = desired_total(horizontal, item_size, 0, 0, start, justification);
        return ComputedLayout {
            desired,
            slots: Vec::new(),
        };
    }

    // CalculateOccupancyMap: tile counts and grid dimensions.
    let row_tile_count = spans.iter().fold(0_u32, |total, &(row_span, _)| {
        total.saturating_add(row_span)
    });
    let column_tile_count = spans.iter().fold(0_u32, |total, &(_, column_span)| {
        total.saturating_add(column_span)
    });
    let (direct_available, indirect_available) =
        oriented(available.width, available.height, horizontal);
    let (direct_item, indirect_item) = oriented(item_width, item_height, horizontal);

    let mut items_per_line: u32 = if direct_available.is_infinite() {
        if horizontal {
            column_tile_count
        } else {
            row_tile_count
        }
    } else if direct_item > 0.0 {
        (direct_available as f64 / direct_item as f64) as u32
    } else {
        u32::MAX
    };
    items_per_line = items_per_line.max(1);
    if request.maximum_rows_or_columns > 0 {
        items_per_line = items_per_line.min(request.maximum_rows_or_columns as u32);
    }

    let mut max_col = if horizontal {
        row_tile_count
    } else {
        column_tile_count
    };
    if !indirect_available.is_infinite() {
        let limit = if indirect_item > 0.0 {
            (indirect_available as f64 / indirect_item as f64).floor() as u32
        } else {
            u32::MAX
        };
        max_col = max_col.min(limit);
    }
    max_col = max_col.max(1);
    let max_row = items_per_line;

    let mut map = OccupancyMap::new(max_row, max_col, child_count as u32);
    for (index, &(row_span, column_span)) in spans.iter().enumerate() {
        let value = (index + 1) as u32;
        if map.find_and_fill(row_span, column_span, value, horizontal) {
            map.element_count = index as u32;
            break;
        }
    }

    // FindUsedGridSize: max occupied internal column / row plus one. Sparse
    // max is equivalent to upstream's full scan.
    let mut max_used_row = 0_u32;
    let mut max_used_col = 0_u32;
    for &(row, col) in map.cells.keys() {
        max_used_row = max_used_row.max(row + 1);
        max_used_col = max_used_col.max(col + 1);
    }
    let line_count = max_used_col;
    let items_per_line = max_used_row;

    let (start, justification) = compute_alignment(
        request.horizontal_alignment,
        request.vertical_alignment,
        available,
        item_size,
        line_count,
        items_per_line,
    );
    let desired = desired_total(
        horizontal,
        item_size,
        line_count,
        items_per_line,
        start,
        justification,
    );

    // ArrangeOverride: each handled item's rectangle, its force-clip
    // expansion and the alignment offsets.
    let mut slots = vec![None; child_count];
    let mut total_justification = Size {
        width: 0.0_f32,
        height: 0.0_f32,
    };
    let handled = (map.element_count as usize).min(child_count);
    for index in 0..handled {
        let (row, col) = map.locations[index];
        let value = (index + 1) as u32;
        let (row_span, col_span) = map.span_at(row, col, value);
        let (original_row_span, original_column_span) = spans[index];
        let mut rect = if horizontal {
            SlotRect {
                x: item_width * row as f32,
                y: item_height * col as f32,
                width: item_width * row_span as f32,
                height: item_height * col_span as f32,
            }
        } else {
            SlotRect {
                x: item_width * col as f32,
                y: item_height * row as f32,
                width: item_width * col_span as f32,
                height: item_height * row_span as f32,
            }
        };

        // Force-clip avoidance: a tile larger than the line that starts at
        // the first row/column keeps its full spanned size.
        if rect.y == 0.0 || rect.x == 0.0 {
            if !horizontal && rect.y == 0.0 && original_row_span >= items_per_line {
                let height = (original_row_span as f32 * item_height).min(final_size.height);
                rect.height = rect.height.max(height);
            } else if horizontal && rect.x == 0.0 && original_column_span >= items_per_line {
                let width = (original_column_span as f32 * item_width).min(final_size.width);
                rect.width = rect.width.max(width);
            }
        }

        let index_u32 = index as u32;
        if items_per_line > 0 && index_u32.is_multiple_of(items_per_line) {
            if horizontal {
                total_justification.width = 0.0;
                total_justification.height =
                    justification.height * ((index_u32 / items_per_line + 1) as f32);
            } else {
                total_justification.height = 0.0;
                total_justification.width =
                    justification.width * ((index_u32 / items_per_line + 1) as f32);
            }
        }
        if horizontal {
            total_justification.width += justification.width;
        } else {
            total_justification.height += justification.height;
        }
        rect.x += start.width + total_justification.width;
        rect.y += start.height + total_justification.height;
        slots[index] = Some(rect);
    }

    ComputedLayout { desired, slots }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::{
        ApproxTextEngine, Color, Core, EventKind, EventPayload, MountItem, Points, Size,
        element::{LayoutDirection, Root},
        platform::Appearance,
    };
    use std::collections::HashMap;

    const EPSILON: f32 = 0.01;

    #[derive(Clone, Copy, Debug)]
    struct StyleSample {
        background: Color,
        overflow_hidden: bool,
        opacity: f32,
        hidden: bool,
    }

    impl Default for StyleSample {
        fn default() -> Self {
            Self {
                background: Color::rgba(0, 0, 0, 0),
                overflow_hidden: false,
                opacity: 1.0,
                hidden: false,
            }
        }
    }

    /// Accumulated mount state across incremental batches.
    #[derive(Default)]
    struct Tree {
        labels: HashMap<u32, String>,
        frames: HashMap<u32, Bounds<Points>>,
        styles: HashMap<u32, StyleSample>,
        parents: HashMap<u32, u32>,
        children: HashMap<u32, Vec<u32>>,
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
                                overflow_hidden: style.overflow_hidden,
                                opacity: style.opacity,
                                hidden: style.hidden,
                            },
                        );
                    }
                    MountItem::Insert {
                        parent,
                        child,
                        before,
                    } => {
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
                    MountItem::Remove { id } | MountItem::Delete { id } => {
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
            let id = self
                .labels
                .iter()
                .find_map(|(id, current)| (current == label).then_some(*id))?;
            let mut frame = *self.frames.get(&id)?;
            let mut current = id;
            // Mount frames are relative to the direct superview. The grid
            // wraps every child in an unlabelled clipping cell, so climb
            // through unlabelled ancestors to report the frame relative to
            // the nearest labelled ancestor (the surrounding controls).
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
                .unwrap_or_else(|| panic!("missing frame for labelled node `{label}`"))
        }

        fn style_of(&self, id: u32) -> StyleSample {
            self.styles.get(&id).copied().unwrap_or_default()
        }

        fn style(&self, label: &str) -> StyleSample {
            self.style_of(self.id(label))
        }

        fn parent_of(&self, id: u32) -> u32 {
            *self
                .parents
                .get(&id)
                .unwrap_or_else(|| panic!("node {id:?} has no parent"))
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

    fn square(label: &'static str) -> impl Element + Styled {
        view().label(label).w(px(100.0)).h(px(100.0))
    }

    fn gallery_grid(settings: VariableSizedWrapGridSettings) -> impl Styled + Accessible {
        fluent_variable_sized_wrap_grid(
            settings
                .item_width(44.0_f32)
                .item_height(44.0_f32)
                .maximum_rows_or_columns(3_i32),
            |grid| {
                grid.child(
                    view()
                        .label("red")
                        .bg(AdaptiveColor::rgb(0xFF0000, 0xFF0000)),
                )
                .child_with_spans(
                    2_i32,
                    1_i32,
                    view()
                        .label("blue")
                        .h(px(80.0_f32))
                        .bg(AdaptiveColor::rgb(0x0000FF, 0x0000FF)),
                )
                .child_with_spans(
                    1_i32,
                    2_i32,
                    view()
                        .label("green")
                        .w(px(80.0_f32))
                        .bg(AdaptiveColor::rgb(0x008000, 0x008000)),
                )
                .child_with_spans(
                    2_i32,
                    2_i32,
                    view()
                        .label("yellow")
                        .w(px(80.0_f32))
                        .h(px(80.0_f32))
                        .bg(AdaptiveColor::rgb(0xFFFF00, 0xFFFF00)),
                )
            },
        )
        .label("gallery")
        .w(px(400.0_f32))
    }

    #[component]
    fn GallerySpecimen() -> impl IntoElement {
        gallery_grid(VariableSizedWrapGridSettings::new())
    }

    #[component]
    fn GalleryHorizontalSpecimen() -> impl IntoElement {
        gallery_grid(VariableSizedWrapGridSettings::new().horizontal())
    }

    #[test]
    fn settings_defaults_and_sanitization_follow_winui() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let settings = VariableSizedWrapGridSettings::new();
        assert_eq!(
            settings.orientation.get_untracked(),
            VariableSizedWrapGridOrientation::Vertical
        );
        assert!(settings.item_width.get_untracked().is_nan());
        assert!(settings.item_height.get_untracked().is_nan());
        assert_eq!(
            settings.horizontal_children_alignment.get_untracked(),
            HorizontalChildrenAlignment::Left
        );
        assert_eq!(
            settings.vertical_children_alignment.get_untracked(),
            VerticalChildrenAlignment::Top
        );
        assert_eq!(settings.maximum_rows_or_columns.get_untracked(), -1);
        assert!(settings.background.is_none());
        assert_eq!(
            VariableSizedWrapGridOrientation::default(),
            VariableSizedWrapGridOrientation::Vertical
        );
        assert_eq!(
            HorizontalChildrenAlignment::default(),
            HorizontalChildrenAlignment::Left
        );
        assert_eq!(
            VerticalChildrenAlignment::default(),
            VerticalChildrenAlignment::Top
        );

        assert_eq!(fixed_item(f32::NAN), None);
        assert_eq!(fixed_item(44.0), Some(44.0));
        assert_eq!(fixed_item(-5.0), Some(0.0));
        assert_eq!(fixed_item(f32::INFINITY), None);
        assert_eq!(fixed_item(f32::NEG_INFINITY), None);
        assert_eq!(sanitize_span(0), 1);
        assert_eq!(sanitize_span(-3), 1);
        assert_eq!(sanitize_span(3), 3);
        assert_eq!(sanitize_span(i32::MAX), MAX_SPAN as u32);
        assert_eq!(sanitize_available(f32::NAN), f32::INFINITY);
        assert_eq!(sanitize_available(-4.0), 0.0);
        assert_eq!(sanitize_available(f32::INFINITY), f32::INFINITY);
        assert_eq!(sanitize_available(300.0), 300.0);

        let built = VariableSizedWrapGridSettings::new()
            .horizontal()
            .item_width(40.0_f32)
            .item_height(30.0_f32)
            .horizontal_children_alignment(HorizontalChildrenAlignment::Center)
            .vertical_children_alignment(VerticalChildrenAlignment::Bottom)
            .maximum_rows_or_columns(3_i32)
            .background(AdaptiveColor::rgb(0xFFFFFF, 0x000000));
        assert_eq!(
            built.orientation.get_untracked(),
            VariableSizedWrapGridOrientation::Horizontal
        );
        assert_eq!(built.item_width.get_untracked(), 40.0);
        assert_eq!(built.item_height.get_untracked(), 30.0);
        assert_eq!(
            built.horizontal_children_alignment.get_untracked(),
            HorizontalChildrenAlignment::Center
        );
        assert_eq!(
            built.vertical_children_alignment.get_untracked(),
            VerticalChildrenAlignment::Bottom
        );
        assert_eq!(built.maximum_rows_or_columns.get_untracked(), 3);
        assert!(built.background.is_some());
        assert_eq!(
            built.clone().vertical().orientation.get_untracked(),
            VariableSizedWrapGridOrientation::Vertical
        );
    }

    #[test]
    fn gallery_vertical_layout_matches_official_sample() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GallerySpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Vertical is the default: three 44 DIP tiles per column, 44 DIP
        // wide × 132 DIP tall, with the 400 DIP explicit width.
        assert_frame(&tree, "gallery", (0.0, 0.0, 400.0, 132.0));
        assert_frame(&tree, "red", (0.0, 0.0, 44.0, 44.0));
        // Blue: 44 × 88 slot (row span 2), 80 DIP tall child centered.
        assert_frame(&tree, "blue", (0.0, 48.0, 44.0, 80.0));
        // Green: 88 × 44 slot (column span 2), 80 DIP wide child centered.
        assert_frame(&tree, "green", (48.0, 0.0, 80.0, 44.0));
        // Yellow: 88 × 88 slot (2 × 2), 80 × 80 child centered.
        assert_frame(&tree, "yellow", (48.0, 48.0, 80.0, 80.0));
        assert_eq!(tree.style("gallery").background, Color::rgba(0, 0, 0, 0));
        assert!(tree.style("gallery").overflow_hidden);
        assert!(!tree.animated);
    }

    #[test]
    fn gallery_horizontal_layout_matches_official_sample() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GalleryHorizontalSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Horizontal: the same four tiles wrap into three columns: the used
        // grid is 88 DIP wide and 220 DIP tall.
        assert_frame(&tree, "gallery", (0.0, 0.0, 400.0, 220.0));
        assert_frame(&tree, "red", (0.0, 0.0, 44.0, 44.0));
        assert_frame(&tree, "blue", (44.0, 4.0, 44.0, 80.0));
        assert_frame(&tree, "green", (4.0, 88.0, 80.0, 44.0));
        assert_frame(&tree, "yellow", (4.0, 136.0, 80.0, 80.0));
        assert!(!tree.animated);
    }

    #[component]
    fn OrientationSwitchSpecimen() -> impl IntoElement {
        let orientation = signal(VariableSizedWrapGridOrientation::Vertical);
        view()
            .flex_col()
            .items_start()
            .child(gallery_grid(
                VariableSizedWrapGridSettings::new().orientation(orientation),
            ))
            .child(
                nsh_base::button()
                    .accessibility_label("Switch orientation")
                    .on_press(move || {
                        orientation.set(match orientation.get_untracked() {
                            VariableSizedWrapGridOrientation::Vertical => {
                                VariableSizedWrapGridOrientation::Horizontal
                            }
                            VariableSizedWrapGridOrientation::Horizontal => {
                                VariableSizedWrapGridOrientation::Vertical
                            }
                        });
                    }),
            )
    }

    #[test]
    fn gallery_orientation_switches_between_vertical_and_horizontal_without_animation() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<OrientationSwitchSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "gallery", (0.0, 0.0, 400.0, 132.0));
        assert_frame(&tree, "yellow", (48.0, 48.0, 80.0, 80.0));
        assert!(!tree.animated);

        let switch = tree.id("Switch orientation");
        assert!(core.component_event(switch, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "gallery", (0.0, 0.0, 400.0, 220.0));
        assert_frame(&tree, "blue", (44.0, 4.0, 44.0, 80.0));
        assert_frame(&tree, "yellow", (4.0, 136.0, 80.0, 80.0));
        assert!(!tree.animated, "changing Orientation must not animate");

        assert!(core.component_event(switch, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "gallery", (0.0, 0.0, 400.0, 132.0));
        assert_frame(&tree, "yellow", (48.0, 48.0, 80.0, 80.0));
        assert!(!tree.animated);
    }

    fn eight_squares(
        labels: [&'static str; 8],
    ) -> impl FnOnce(VariableSizedWrapGridBuilder) -> VariableSizedWrapGridBuilder {
        move |grid| {
            let mut grid = grid;
            for label in labels {
                grid = grid.child(square(label));
            }
            grid
        }
    }

    #[component]
    fn OfficialWrapSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_variable_sized_wrap_grid(
                    VariableSizedWrapGridSettings::new()
                        .item_width(100.0_f32)
                        .item_height(100.0_f32),
                    eight_squares(["v0", "v1", "v2", "v3", "v4", "v5", "v6", "v7"]),
                )
                .label("wrap-vertical")
                .w(px(300.0_f32))
                .h(px(300.0_f32)),
            )
            .child(
                fluent_variable_sized_wrap_grid(
                    VariableSizedWrapGridSettings::new()
                        .horizontal()
                        .item_width(100.0_f32)
                        .item_height(100.0_f32),
                    eight_squares(["h0", "h1", "h2", "h3", "h4", "h5", "h6", "h7"]),
                )
                .label("wrap-horizontal")
                .w(px(300.0_f32))
                .h(px(300.0_f32)),
            )
    }

    #[test]
    fn official_wrap_positions_match_winui_integration_tests() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<OfficialWrapSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "wrap-vertical", (0.0, 0.0, 300.0, 300.0));
        assert_frame(&tree, "wrap-horizontal", (0.0, 300.0, 300.0, 300.0));
        for index in 0..8_usize {
            let vertical = format!("v{index}");
            assert_frame(
                &tree,
                &vertical,
                (
                    100.0 * (index / 3) as f32,
                    100.0 * (index % 3) as f32,
                    100.0,
                    100.0,
                ),
            );
            let horizontal = format!("h{index}");
            assert_frame(
                &tree,
                &horizontal,
                (
                    100.0 * (index % 3) as f32,
                    100.0 * (index / 3) as f32,
                    100.0,
                    100.0,
                ),
            );
        }
        assert!(!tree.animated);
    }

    #[component]
    fn SpanSpecimen() -> impl IntoElement {
        fluent_variable_sized_wrap_grid(
            VariableSizedWrapGridSettings::new()
                .horizontal()
                .item_width(100.0_f32)
                .item_height(100.0_f32),
            |grid| {
                grid.child_with_spans(1_i32, 2_i32, square("item0"))
                    .child(square("item1"))
                    .child_with_spans(2_i32, 1_i32, square("item2"))
                    .child(square("item3"))
                    .child(square("item4"))
                    .child(square("item5"))
                    .child(square("item6"))
                    .child(square("item7"))
            },
        )
        .label("spans")
        .w(px(300.0_f32))
        .h(px(300.0_f32))
    }

    #[test]
    fn row_and_column_spans_match_winui_integration_tests() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<SpanSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "spans", (0.0, 0.0, 300.0, 300.0));
        // Children with explicit 100 × 100 sizes are centered in their
        // spanned slots under WinUI's default Stretch alignment.
        assert_frame(&tree, "item0", (50.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "item1", (200.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "item2", (0.0, 150.0, 100.0, 100.0));
        assert_frame(&tree, "item3", (100.0, 100.0, 100.0, 100.0));
        assert_frame(&tree, "item4", (200.0, 100.0, 100.0, 100.0));
        assert_frame(&tree, "item5", (100.0, 200.0, 100.0, 100.0));
        assert_frame(&tree, "item6", (200.0, 200.0, 100.0, 100.0));
        let item7 = tree
            .frame_opt("item7")
            .expect("the eighth child stays mounted");
        assert_eq!(
            xywh(&item7),
            (0.0, 0.0, 0.0, 0.0),
            "the eighth child past the full 3 × 3 occupancy map is not arranged"
        );
        let item7_cell = tree.parent_of(tree.id("item7"));
        assert!(
            tree.style_of(item7_cell).hidden,
            "its tile cell is display: none"
        );
        assert!(!tree.animated);
    }

    #[component]
    fn MaximumSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_variable_sized_wrap_grid(
                    VariableSizedWrapGridSettings::new()
                        .item_width(100.0_f32)
                        .item_height(100.0_f32)
                        .maximum_rows_or_columns(3_i32),
                    eight_squares(["m0", "m1", "m2", "m3", "m4", "m5", "m6", "m7"]),
                )
                .label("maximum"),
            )
            .child(
                fluent_variable_sized_wrap_grid(
                    VariableSizedWrapGridSettings::new()
                        .item_width(100.0_f32)
                        .item_height(100.0_f32)
                        .maximum_rows_or_columns(0_i32),
                    eight_squares(["u0", "u1", "u2", "u3", "u4", "u5", "u6", "u7"]),
                )
                .label("unlimited"),
            )
    }

    #[test]
    fn maximum_rows_or_columns_limits_the_line_and_non_positive_values_do_not() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<MaximumSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Three rows per column, wrapping into columns: 3 × 3 used tiles.
        assert_frame(&tree, "maximum", (0.0, 0.0, 300.0, 300.0));
        for index in 0..8_usize {
            let label = format!("m{index}");
            assert_frame(
                &tree,
                &label,
                (
                    100.0 * (index / 3) as f32,
                    100.0 * (index % 3) as f32,
                    100.0,
                    100.0,
                ),
            );
        }

        // Zero (like -1) does not limit the line: one column of 8 tiles.
        assert_frame(&tree, "unlimited", (0.0, 300.0, 100.0, 800.0));
        for index in 0..8_usize {
            let label = format!("u{index}");
            assert_frame(&tree, &label, (0.0, 100.0 * index as f32, 100.0, 100.0));
        }
        assert!(!tree.animated);
    }

    fn aligned_grid(
        settings: VariableSizedWrapGridSettings,
        first: &'static str,
        second: &'static str,
    ) -> impl Styled + Accessible {
        fluent_variable_sized_wrap_grid(
            settings.item_width(100.0_f32).item_height(100.0_f32),
            move |grid| grid.child(square(first)).child(square(second)),
        )
        .label("aligned")
        .w(px(400.0_f32))
        .h(px(300.0_f32))
    }

    #[component]
    fn AlignmentCenterSpecimen() -> impl IntoElement {
        aligned_grid(
            VariableSizedWrapGridSettings::new()
                .horizontal_children_alignment(HorizontalChildrenAlignment::Center)
                .vertical_children_alignment(VerticalChildrenAlignment::Center),
            "center-a",
            "center-b",
        )
    }

    #[component]
    fn AlignmentRightBottomSpecimen() -> impl IntoElement {
        aligned_grid(
            VariableSizedWrapGridSettings::new()
                .horizontal_children_alignment(HorizontalChildrenAlignment::Right)
                .vertical_children_alignment(VerticalChildrenAlignment::Bottom),
            "right-a",
            "right-b",
        )
    }

    #[component]
    fn AlignmentStretchSpecimen() -> impl IntoElement {
        fluent_variable_sized_wrap_grid(
            VariableSizedWrapGridSettings::new()
                .horizontal_children_alignment(HorizontalChildrenAlignment::Stretch)
                .vertical_children_alignment(VerticalChildrenAlignment::Stretch)
                .item_width(100.0_f32)
                .item_height(100.0_f32),
            |grid| {
                grid.child(square("stretch-0"))
                    .child(square("stretch-1"))
                    .child(square("stretch-2"))
                    .child(square("stretch-3"))
            },
        )
        .label("stretch")
        .w(px(500.0_f32))
        .h(px(300.0_f32))
    }

    #[component]
    fn AlignmentDefaultSpecimen() -> impl IntoElement {
        aligned_grid(
            VariableSizedWrapGridSettings::new(),
            "default-a",
            "default-b",
        )
    }

    #[test]
    fn children_alignment_offsets_follow_winui() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AlignmentDefaultSpecimen>(|| ()));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "aligned", (0.0, 0.0, 400.0, 300.0));
        assert_frame(&tree, "default-a", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "default-b", (0.0, 100.0, 100.0, 100.0));
        assert!(!tree.animated);

        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AlignmentCenterSpecimen>(|| ()));
        flush(&mut core, &mut tree);
        // One column of two rows: (400 - 100) / 2 = 150, (300 - 200) / 2 = 50.
        assert_frame(&tree, "center-a", (150.0, 50.0, 100.0, 100.0));
        assert_frame(&tree, "center-b", (150.0, 150.0, 100.0, 100.0));
        assert!(!tree.animated);

        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AlignmentRightBottomSpecimen>(|| ()));
        flush(&mut core, &mut tree);
        // Right: 400 - 100 = 300; Bottom: 300 - 200 = 100.
        assert_frame(&tree, "right-a", (300.0, 100.0, 100.0, 100.0));
        assert_frame(&tree, "right-b", (300.0, 200.0, 100.0, 100.0));
        assert!(!tree.animated);

        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AlignmentStretchSpecimen>(|| ()));
        flush(&mut core, &mut tree);
        // Two columns and three rows: width gap (500 - 200) / 3 = 100, so
        // column 0 starts at 100 and column 1 at 100 + 100 + 100 = 300.
        assert_frame(&tree, "stretch", (0.0, 0.0, 500.0, 300.0));
        assert_frame(&tree, "stretch-0", (100.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "stretch-1", (100.0, 100.0, 100.0, 100.0));
        assert_frame(&tree, "stretch-2", (100.0, 200.0, 100.0, 100.0));
        assert_frame(&tree, "stretch-3", (300.0, 0.0, 100.0, 100.0));
        assert!(!tree.animated);
    }

    #[component]
    fn AutoItemSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_variable_sized_wrap_grid(VariableSizedWrapGridSettings::new(), |grid| {
                grid.child(view().label("auto-first").w(px(60.0_f32)).h(px(40.0_f32)))
                    .child(
                        view()
                            .label("auto-second")
                            .w(px(200.0_f32))
                            .h(px(200.0_f32)),
                    )
                    .child(view().label("auto-third").w(px(60.0_f32)).h(px(40.0_f32)))
            })
            .label("auto"),
        )
    }

    #[component]
    fn FixedWidthAutoHeightSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_variable_sized_wrap_grid(
                VariableSizedWrapGridSettings::new().item_width(50.0_f32),
                |grid| {
                    grid.child(view().label("fixed-width-first").h(px(30.0_f32)))
                        .child(view().label("fixed-width-second").h(px(30.0_f32)))
                },
            )
            .label("fixed-width"),
        )
    }

    #[test]
    fn auto_item_sizes_take_the_first_child_desired_size() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AutoItemSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Both item axes are automatic and the first child is 60 × 40, so
        // the three tiles stack in one 60 × 40 column.
        assert_frame(&tree, "auto", (0.0, 0.0, 60.0, 120.0));
        assert_frame(&tree, "auto-first", (0.0, 0.0, 60.0, 40.0));
        // A larger fixed child overflows its tile and is not centered.
        assert_frame(&tree, "auto-second", (0.0, 40.0, 200.0, 200.0));
        assert_frame(&tree, "auto-third", (0.0, 80.0, 60.0, 40.0));
        assert!(!tree.animated);

        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<FixedWidthAutoHeightSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Fixed 50 DIP width, automatic 30 DIP height from the first child;
        // the child stretches to the fixed width.
        assert_frame(&tree, "fixed-width", (0.0, 0.0, 50.0, 60.0));
        assert_frame(&tree, "fixed-width-first", (0.0, 0.0, 50.0, 30.0));
        assert_frame(&tree, "fixed-width-second", (0.0, 30.0, 50.0, 30.0));
        assert!(!tree.animated);
    }

    #[component]
    fn ReactiveSpecimen() -> impl IntoElement {
        let wide = signal(false);
        let blue = signal(false);
        let item_width: Prop<f32> =
            computed(move || if wide.get() { 80.0_f32 } else { 50.0_f32 }).into();
        let background: Prop<AdaptiveColor> = computed(move || {
            if blue.get() {
                AdaptiveColor::rgb(0x0000FF, 0xFFFF00)
            } else {
                AdaptiveColor::rgb(0xFF0000, 0x00FF00)
            }
        })
        .into();
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_variable_sized_wrap_grid(
                    VariableSizedWrapGridSettings::new()
                        .item_width(item_width)
                        .item_height(50.0_f32)
                        .background(background),
                    |grid| {
                        grid.child(view().label("r1").w(px(50.0_f32)).h(px(50.0_f32)))
                            .child(view().label("r2").w(px(50.0_f32)).h(px(50.0_f32)))
                            .child(view().label("r3").w(px(50.0_f32)).h(px(50.0_f32)))
                            .child(view().label("r4").w(px(50.0_f32)).h(px(50.0_f32)))
                    },
                )
                .label("reactive"),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Widen item")
                    .on_press(move || wide.set(!wide.get_untracked())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Recolor grid")
                    .on_press(move || blue.set(!blue.get_untracked())),
            )
    }

    #[test]
    fn reactive_item_width_background_and_appearance_apply_immediately() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ReactiveSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "reactive", (0.0, 0.0, 50.0, 200.0));
        assert_frame(&tree, "r1", (0.0, 0.0, 50.0, 50.0));
        assert_frame(&tree, "r4", (0.0, 150.0, 50.0, 50.0));
        assert_eq!(
            tree.style("reactive").background,
            Color::rgba(255, 0, 0, 255)
        );
        assert!(!tree.animated);

        let widen = tree.id("Widen item");
        assert!(core.component_event(widen, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // Wider 80 DIP tiles: the fixed 50 × 50 children are centered.
        assert_frame(&tree, "reactive", (0.0, 0.0, 80.0, 200.0));
        assert_frame(&tree, "r1", (15.0, 0.0, 50.0, 50.0));
        assert_frame(&tree, "r4", (15.0, 150.0, 50.0, 50.0));
        assert!(!tree.animated);

        let recolor = tree.id("Recolor grid");
        assert!(core.component_event(recolor, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_eq!(
            tree.style("reactive").background,
            Color::rgba(0, 0, 255, 255)
        );

        core.set_appearance(Appearance::Dark);
        flush(&mut core, &mut tree);
        assert_eq!(
            tree.style("reactive").background,
            Color::rgba(255, 255, 0, 255)
        );
        assert!(!tree.animated);
    }

    #[component]
    fn SpanSwitchSpecimen() -> impl IntoElement {
        let wide = signal(false);
        let column_span: Prop<i32> =
            computed(move || if wide.get() { 2_i32 } else { 1_i32 }).into();
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_variable_sized_wrap_grid(
                    VariableSizedWrapGridSettings::new()
                        .horizontal()
                        .item_width(100.0_f32)
                        .item_height(100.0_f32),
                    |grid| {
                        grid.child_with_spans(1_i32, column_span, square("span0"))
                            .child(square("span1"))
                    },
                )
                .label("span-panel"),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Widen span")
                    .on_press(move || wide.set(!wide.get_untracked())),
            )
    }

    #[test]
    fn reactive_spans_reflow_the_grid_without_animation() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<SpanSwitchSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "span-panel", (0.0, 0.0, 200.0, 100.0));
        assert_frame(&tree, "span0", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "span1", (100.0, 0.0, 100.0, 100.0));
        assert!(!tree.animated);

        let widen = tree.id("Widen span");
        assert!(core.component_event(widen, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // Column span 2: item 0 occupies a 200 DIP wide slot and is centered
        // in it, and item 1 moves to the next tile.
        assert_frame(&tree, "span-panel", (0.0, 0.0, 300.0, 100.0));
        assert_frame(&tree, "span0", (50.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "span1", (200.0, 0.0, 100.0, 100.0));
        assert!(!tree.animated);

        assert!(core.component_event(widen, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "span-panel", (0.0, 0.0, 200.0, 100.0));
        assert_frame(&tree, "span0", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "span1", (100.0, 0.0, 100.0, 100.0));
        assert!(!tree.animated);
    }

    #[component]
    fn MaxWidthReflowSpecimen() -> impl IntoElement {
        let max_width = signal(200.0_f32);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_variable_sized_wrap_grid(
                    VariableSizedWrapGridSettings::new()
                        .horizontal()
                        .item_width(100.0_f32)
                        .item_height(100.0_f32),
                    eight_squares(["w0", "w1", "w2", "w3", "w4", "w5", "w6", "w7"]),
                )
                .label("max-width-panel")
                .max_w(move || px(max_width.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Widen max width")
                    .on_press(move || {
                        max_width.set(if max_width.get_untracked() == 200.0 {
                            400.0
                        } else {
                            200.0
                        });
                    }),
            )
    }

    #[test]
    fn relaxing_max_width_reflows_auto_sized_panel() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<MaxWidthReflowSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Constrained to 200 DIP: two tiles per row, four rows, panel height
        // from the grid's own desired size.
        assert_frame(&tree, "max-width-panel", (0.0, 0.0, 200.0, 400.0));
        assert_frame(&tree, "w0", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "w1", (100.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "w2", (0.0, 100.0, 100.0, 100.0));
        assert_frame(&tree, "w7", (100.0, 300.0, 100.0, 100.0));
        assert!(!tree.animated);

        let widen = tree.id("Widen max width");
        assert!(core.component_event(widen, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // Relaxed to 400 DIP: four tiles per row, two rows; the panel grows
        // to 400 × 200 instead of keeping the old constrained size.
        assert_frame(&tree, "max-width-panel", (0.0, 0.0, 400.0, 200.0));
        assert_frame(&tree, "w3", (300.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "w4", (0.0, 100.0, 100.0, 100.0));
        assert_frame(&tree, "w7", (300.0, 100.0, 100.0, 100.0));
        assert!(!tree.animated);

        assert!(core.component_event(widen, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "max-width-panel", (0.0, 0.0, 200.0, 400.0));
        assert_frame(&tree, "w7", (100.0, 300.0, 100.0, 100.0));
        assert!(!tree.animated);
    }

    #[component]
    fn MaxHeightReflowSpecimen() -> impl IntoElement {
        let max_height = signal(200.0_f32);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_variable_sized_wrap_grid(
                    VariableSizedWrapGridSettings::new()
                        .item_width(100.0_f32)
                        .item_height(100.0_f32),
                    eight_squares(["t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7"]),
                )
                .label("max-height-panel")
                .max_h(move || px(max_height.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Heighten max height")
                    .on_press(move || {
                        max_height.set(if max_height.get_untracked() == 200.0 {
                            400.0
                        } else {
                            200.0
                        });
                    }),
            )
    }

    #[test]
    fn relaxing_max_height_reflows_auto_sized_panel() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<MaxHeightReflowSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Vertical orientation constrained to a 200 DIP height: two rows per
        // column, four columns.
        assert_frame(&tree, "max-height-panel", (0.0, 0.0, 400.0, 200.0));
        assert_frame(&tree, "t0", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "t1", (0.0, 100.0, 100.0, 100.0));
        assert_frame(&tree, "t2", (100.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "t7", (300.0, 100.0, 100.0, 100.0));
        assert!(!tree.animated);

        let heighten = tree.id("Heighten max height");
        assert!(core.component_event(heighten, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        // Relaxed to 400 DIP: four rows per column, two columns.
        assert_frame(&tree, "max-height-panel", (0.0, 0.0, 200.0, 400.0));
        assert_frame(&tree, "t3", (0.0, 300.0, 100.0, 100.0));
        assert_frame(&tree, "t4", (100.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "t7", (100.0, 300.0, 100.0, 100.0));
        assert!(!tree.animated);

        assert!(core.component_event(heighten, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "max-height-panel", (0.0, 0.0, 400.0, 200.0));
        assert_frame(&tree, "t7", (300.0, 100.0, 100.0, 100.0));
        assert!(!tree.animated);
    }

    #[component]
    fn HiddenSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_variable_sized_wrap_grid(
                VariableSizedWrapGridSettings::new()
                    .item_width(100.0_f32)
                    .item_height(100.0_f32),
                |grid| {
                    grid.child(square("hidden-0"))
                        .child(square("hidden-1").hidden())
                        .child(square("hidden-2"))
                },
            )
            .label("hidden-panel"),
        )
    }

    #[test]
    fn hidden_children_still_occupy_tiles_like_winui() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<HiddenSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Upstream's occupancy map and arrange loop never check Visibility,
        // so the collapsed middle child keeps its tile.
        assert_frame(&tree, "hidden-panel", (0.0, 0.0, 100.0, 300.0));
        assert_frame(&tree, "hidden-0", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "hidden-2", (0.0, 200.0, 100.0, 100.0));
        assert!(!tree.animated);
    }

    #[component]
    fn ClipSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_variable_sized_wrap_grid(
                VariableSizedWrapGridSettings::new()
                    .item_width(100.0_f32)
                    .item_height(100.0_f32),
                |grid| {
                    grid.child(view().label("big").w(px(200.0_f32)).h(px(200.0_f32)))
                        .child(square("small"))
                },
            )
            .label("clip-panel"),
        )
    }

    #[test]
    fn oversized_children_stay_at_start_and_are_clipped_by_tile_and_panel() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ClipSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "clip-panel", (0.0, 0.0, 100.0, 200.0));
        // The 200 × 200 child is larger than its 100 × 100 tile: WinUI's
        // Stretch alignment degenerates to left/top, and both the cell and
        // the panel clip it.
        assert_frame(&tree, "big", (0.0, 0.0, 200.0, 200.0));
        assert_frame(&tree, "small", (0.0, 100.0, 100.0, 100.0));
        assert!(tree.style("clip-panel").overflow_hidden);
        let big = tree.id("big");
        let cell = tree.parent_of(big);
        assert_eq!(xywh(&tree.frame_of(cell)), (0.0, 0.0, 100.0, 100.0));
        let cell_style = tree.style_of(cell);
        assert!(cell_style.overflow_hidden);
        assert_eq!(cell_style.opacity, 1.0);
        assert!(!cell_style.hidden);
        assert_eq!(tree.style("clip-panel").background, Color::rgba(0, 0, 0, 0));
        assert!(!tree.animated);
    }

    #[component]
    fn RtlSpecimen() -> impl IntoElement {
        view()
            .direction(LayoutDirection::Rtl)
            .w(px(300.0_f32))
            .h(px(300.0_f32))
            .child(
                fluent_variable_sized_wrap_grid(
                    VariableSizedWrapGridSettings::new()
                        .horizontal()
                        .item_width(100.0_f32)
                        .item_height(100.0_f32),
                    |grid| grid.child(square("rtl-0")).child(square("rtl-1")),
                )
                .label("rtl-panel"),
            )
    }

    #[test]
    fn right_to_left_layout_keeps_physical_tile_positions() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<RtlSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // WinUI's VariableSizedWrapGrid has no RTL mirroring; tiles stay at
        // physical left/top positions.
        assert_frame(&tree, "rtl-0", (0.0, 0.0, 100.0, 100.0));
        assert_frame(&tree, "rtl-1", (100.0, 0.0, 100.0, 100.0));
        assert!(!tree.animated);
    }

    #[test]
    fn pure_layout_matches_official_span_example_and_alignment_quirk() {
        let spans = [
            (1_i32, 2_i32),
            (1, 1),
            (2, 1),
            (1, 1),
            (1, 1),
            (1, 1),
            (1, 1),
            (1, 1),
        ];
        let request = LayoutRequest {
            orientation: VariableSizedWrapGridOrientation::Horizontal,
            item_width: 100.0,
            item_height: 100.0,
            maximum_rows_or_columns: -1,
            horizontal_alignment: HorizontalChildrenAlignment::Left,
            vertical_alignment: VerticalChildrenAlignment::Top,
            available: Size {
                width: 300.0,
                height: 300.0,
            },
            spans: &spans,
            first_desired: Size {
                width: 0.0,
                height: 0.0,
            },
            final_size: Size {
                width: 300.0,
                height: 300.0,
            },
        };
        let layout = compute_layout(&request);
        assert_eq!(
            layout.desired,
            Size {
                width: 300.0,
                height: 300.0
            }
        );
        let expected = [
            Some((0.0, 0.0, 200.0, 100.0)),
            Some((200.0, 0.0, 100.0, 100.0)),
            Some((0.0, 100.0, 100.0, 200.0)),
            Some((100.0, 100.0, 100.0, 100.0)),
            Some((200.0, 100.0, 100.0, 100.0)),
            Some((100.0, 200.0, 100.0, 100.0)),
            Some((200.0, 200.0, 100.0, 100.0)),
            None,
        ];
        for (slot, expected) in layout.slots.iter().zip(expected) {
            let actual = slot.map(|rect| (rect.x, rect.y, rect.width, rect.height));
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn pure_layout_reproduces_horizontal_alignment_count_quirk_and_empty_panel() {
        let spans = [(1_i32, 1_i32), (1, 1)];
        let request = LayoutRequest {
            orientation: VariableSizedWrapGridOrientation::Horizontal,
            item_width: 100.0,
            item_height: 100.0,
            maximum_rows_or_columns: -1,
            horizontal_alignment: HorizontalChildrenAlignment::Center,
            vertical_alignment: VerticalChildrenAlignment::Center,
            available: Size {
                width: 400.0,
                height: 300.0,
            },
            spans: &spans,
            first_desired: Size {
                width: 0.0,
                height: 0.0,
            },
            final_size: Size {
                width: 400.0,
                height: 300.0,
            },
        };
        let layout = compute_layout(&request);
        // Horizontal: the two tiles use two X tiles and one Y tile, so the
        // used counts are line_count = 1 and items_per_line = 2. Upstream's
        // ComputeHorizontalAndVerticalAlignment reads `isHorizontal` before
        // `get_Orientation`, so the width offset is computed with line_count
        // (1 × 100 = 100 required, centered at 150) instead of items_per_line.
        assert_eq!(
            layout.desired,
            Size {
                width: 500.0,
                height: 200.0
            }
        );
        let first = layout.slots[0].unwrap();
        assert_eq!(
            (first.x, first.y, first.width, first.height),
            (150.0, 50.0, 100.0, 100.0)
        );
        let second = layout.slots[1].unwrap();
        assert_eq!(
            (second.x, second.y, second.width, second.height),
            (250.0, 50.0, 100.0, 100.0)
        );

        // Empty panel: MeasureOverride still runs the alignment formula.
        let empty: &[(i32, i32)] = &[];
        let empty_desired = |horizontal_alignment, vertical_alignment, available| {
            compute_layout(&LayoutRequest {
                orientation: VariableSizedWrapGridOrientation::Vertical,
                item_width: 100.0,
                item_height: 100.0,
                maximum_rows_or_columns: -1,
                horizontal_alignment,
                vertical_alignment,
                available,
                spans: empty,
                first_desired: Size {
                    width: 0.0,
                    height: 0.0,
                },
                final_size: available,
            })
            .desired
        };
        let available = Size {
            width: 400.0,
            height: 300.0,
        };
        assert_eq!(
            empty_desired(
                HorizontalChildrenAlignment::Left,
                VerticalChildrenAlignment::Top,
                available
            ),
            Size {
                width: 0.0,
                height: 0.0
            }
        );
        assert_eq!(
            empty_desired(
                HorizontalChildrenAlignment::Center,
                VerticalChildrenAlignment::Center,
                available
            ),
            Size {
                width: 400.0,
                height: 300.0
            }
        );
        // Right/Bottom count the starting offset on both sides, like WinUI.
        assert_eq!(
            empty_desired(
                HorizontalChildrenAlignment::Right,
                VerticalChildrenAlignment::Bottom,
                available
            ),
            Size {
                width: 800.0,
                height: 600.0
            }
        );
        assert_eq!(
            empty_desired(
                HorizontalChildrenAlignment::Stretch,
                VerticalChildrenAlignment::Stretch,
                available
            ),
            Size {
                width: 400.0,
                height: 300.0
            }
        );
        let unbounded = Size {
            width: f32::INFINITY,
            height: f32::INFINITY,
        };
        assert_eq!(
            empty_desired(
                HorizontalChildrenAlignment::Center,
                VerticalChildrenAlignment::Center,
                unbounded
            ),
            Size {
                width: 0.0,
                height: 0.0
            }
        );
    }
}
