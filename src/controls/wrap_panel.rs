//! WinUI's `WrapPanel`: lays children out in lines, wrapping to a new line
//! when the next child does not fit, with optional `ItemSpacing`,
//! `LineSpacing`, `Padding`, `Orientation`, `ItemsStretch` and background.
//!
//! `WrapPanel` is a `Panel`, not a `Control`: plain WinUI `WrapPanel` has no
//! template, visual states, focus handling or animation of its own. It
//! measures every child against the available size minus `Padding`, wraps
//! children into lines along `Orientation` (default `Horizontal`) separated
//! by `ItemSpacing` and `LineSpacing`, skips collapsed children without
//! adding spacing, and stretches the last child to the remaining line space
//! when `ItemsStretch` is `Last`.
//!
//! The layout follows Microsoft's implementation (`WrapPanel.cpp`,
//! `WrapPanel.h` and `WrapPanel.idl`, commit `144a053`) over NSH's flex
//! container with wrapping. Auto-sized children are stretched across the
//! line cross axis, fixed-size children are centered in their line slot like
//! WinUI's default `Stretch` alignment, and overflowing content is clipped
//! to the panel bounds.
//!
//! ```ignore
//! use fluent_nsh::controls::{
//!     WrapPanelItemsStretch, WrapPanelSettings, fluent_wrap_panel,
//! };
//!
//! let panel = fluent_wrap_panel(
//!     WrapPanelSettings::new()
//!         .item_spacing(4.0_f32)
//!         .line_spacing(4.0_f32)
//!         .items_stretch(WrapPanelItemsStretch::Last),
//!     |wrap| wrap.child(red).child(blue).child(green),
//! )
//! .w(px(132.0));
//! ```

use std::cell::Cell;
use std::rc::Rc;

use nsh_core::element::{
    AnyElement, ElNode, Element, Interactive, IntoElement, Style, Styled, element_ref,
};
use nsh_core::prelude::*;
use nsh_core::{PropertyValue, StyleKey, StyleValue};

/// Distance, in DIPs, under which a child's observed origin counts as the
/// CSS start position (no alignment applied by the child itself).
const START_EPSILON: f32 = 0.01;

/// Tolerance, in DIPs, when grouping laid-out children into lines by their
/// main-axis start positions.
const LINE_TOLERANCE: f32 = 0.5;

/// Wrapping direction of a [`fluent_wrap_panel`], matching WinUI's
/// `Orientation`. The default is [`Horizontal`](Self::Horizontal).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WrapPanelOrientation {
    /// Children fill lines left to right, wrapping to the next row
    /// (`Orientation.Horizontal`, the default). Right to left in
    /// right-to-left layout.
    #[default]
    Horizontal,
    /// Children fill columns top to bottom, wrapping to the next column
    /// (`Orientation.Vertical`). Columns run right to left in right-to-left
    /// layout.
    Vertical,
}

/// How the last child fills its line, matching WinUI's
/// `WrapPanelItemsStretch`. The default is [`None`](Self::None).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WrapPanelItemsStretch {
    /// Every child keeps its desired size along the wrapping axis (the
    /// default).
    #[default]
    None,
    /// The last child is stretched to fill the remaining space on its line.
    Last,
}

/// Appearance and layout settings of a [`fluent_wrap_panel`].
///
/// Orientation, item spacing, line spacing, padding, items stretch and
/// background are reactive and follow signals, memos and appearance changes.
#[derive(Clone, Debug)]
pub struct WrapPanelSettings {
    /// `Orientation` (default [`WrapPanelOrientation::Horizontal`]).
    /// Reactive.
    pub orientation: Prop<WrapPanelOrientation>,
    /// `ItemSpacing` in DIPs (default `0`), added between adjacent visible
    /// children along the wrapping axis. Negative finite values pull
    /// children together and overlap them. Reactive.
    pub item_spacing: Prop<f32>,
    /// `LineSpacing` in DIPs (default `0`), added between adjacent lines of
    /// visible children across the wrapping axis. Negative finite values
    /// overlap lines. Reactive.
    pub line_spacing: Prop<f32>,
    /// `Padding` in DIPs (default `0`). Reactive.
    pub padding: Prop<Edges<f32>>,
    /// `ItemsStretch` (default [`WrapPanelItemsStretch::None`]). Reactive.
    pub items_stretch: Prop<WrapPanelItemsStretch>,
    /// `Panel.Background`; `None` paints nothing, like the null default.
    /// Reactive.
    pub background: Option<Prop<AdaptiveColor>>,
}

impl Default for WrapPanelSettings {
    fn default() -> Self {
        Self {
            orientation: Prop::from(WrapPanelOrientation::Horizontal),
            item_spacing: Prop::from(0.0_f32),
            line_spacing: Prop::from(0.0_f32),
            padding: Prop::from(Edges::all(0.0_f32)),
            items_stretch: Prop::from(WrapPanelItemsStretch::None),
            background: None,
        }
    }
}

impl WrapPanelSettings {
    /// The default settings: horizontal, no item or line spacing, no
    /// padding, no last-child stretch and no background.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `Orientation`. Reactive.
    pub fn orientation(mut self, orientation: impl Into<Prop<WrapPanelOrientation>>) -> Self {
        self.orientation = orientation.into();
        self
    }

    /// Sets `Orientation` to `Horizontal` (the default).
    pub fn horizontal(self) -> Self {
        self.orientation(WrapPanelOrientation::Horizontal)
    }

    /// Sets `Orientation` to `Vertical`.
    pub fn vertical(self) -> Self {
        self.orientation(WrapPanelOrientation::Vertical)
    }

    /// Sets `ItemSpacing` in DIPs. Reactive.
    pub fn item_spacing(mut self, spacing: impl Into<Prop<f32>>) -> Self {
        self.item_spacing = spacing.into();
        self
    }

    /// Sets `LineSpacing` in DIPs. Reactive.
    pub fn line_spacing(mut self, spacing: impl Into<Prop<f32>>) -> Self {
        self.line_spacing = spacing.into();
        self
    }

    /// Sets both `ItemSpacing` and `LineSpacing` in DIPs. Reactive.
    pub fn spacing(self, spacing: impl Into<Prop<f32>>) -> Self {
        let spacing = spacing.into();
        self.item_spacing(spacing).line_spacing(spacing)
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

    /// Sets `ItemsStretch`. Reactive.
    pub fn items_stretch(mut self, stretch: impl Into<Prop<WrapPanelItemsStretch>>) -> Self {
        self.items_stretch = stretch.into();
        self
    }

    /// Sets `Background`. Reactive.
    pub fn background(mut self, color: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.background = Some(color.into());
        self
    }
}

/// One child of a [`WrapPanelBuilder`], with the handles its offsets and
/// line stretching use.
struct WrapPanelEntry {
    element: AnyElement,
    offset_x: Signal<f32>,
    offset_y: Signal<f32>,
    frame: Signal<Bounds<Points>>,
    seen: Rc<Cell<bool>>,
    observed_x: Rc<Cell<f32>>,
    observed_y: Rc<Cell<f32>>,
    is_last: Rc<Cell<bool>>,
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

/// The child list of a [`fluent_wrap_panel`].
///
/// Children are laid out in declaration order. Hidden children (NSH's
/// `.hidden()`, WinUI's `Visibility.Collapsed`) take no space and no spacing.
/// Children keep their desired size along the wrapping axis, stretch across
/// the line cross axis when auto-sized, and keep smaller explicit cross sizes
/// centered in their line slot.
#[derive(Default)]
pub struct WrapPanelBuilder {
    children: Vec<WrapPanelEntry>,
    items_stretch: Prop<WrapPanelItemsStretch>,
}

impl WrapPanelBuilder {
    /// An empty child list with `ItemsStretch.None`.
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            items_stretch: Prop::from(WrapPanelItemsStretch::None),
        }
    }

    fn with_items_stretch(items_stretch: Prop<WrapPanelItemsStretch>) -> Self {
        Self {
            children: Vec::new(),
            items_stretch,
        }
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
        let applied_x = applied_offset_x.clone();
        let applied_y = applied_offset_y.clone();
        let is_last = Rc::new(Cell::new(false));
        let last_flag = is_last.clone();
        let stretch = self.items_stretch;
        let placed = child
            // The panel owns the child's centering inside its line slot.
            .relative()
            .left(move || {
                let value = finite_or_zero(offset_x.get());
                applied_x.set(value);
                px(value)
            })
            .top(move || {
                let value = finite_or_zero(offset_y.get());
                applied_y.set(value);
                px(value)
            })
            // WinUI measures a child against the line's available size and
            // clamps its desired size to it; CSS flex items may shrink an
            // oversized item down to the line when the automatic minimum size
            // is cleared.
            .flex_grow(move || {
                if last_flag.get() && stretch.get() == WrapPanelItemsStretch::Last {
                    1.0_f32
                } else {
                    0.0_f32
                }
            })
            .flex_shrink(1.0)
            .min_w(px(0.0))
            .min_h(px(0.0));
        let frame = signal(Bounds::default());
        let seen = Rc::new(Cell::new(false));
        let observed_x = Rc::new(Cell::new(0.0_f32));
        let observed_y = Rc::new(Cell::new(0.0_f32));
        let applied_x_watch = applied_offset_x.clone();
        let applied_y_watch = applied_offset_y.clone();
        let observed_x_watch = observed_x.clone();
        let observed_y_watch = observed_y.clone();
        let seen_watch = seen.clone();
        let frame_signal = frame;
        // Listen on the child's own node instead of taking its `ElementRef`,
        // which the child (or its caller) may already have bound.
        let placed = LayoutTap(placed).on_layout(move |frame_ref: &Bounds<Points>| {
            // The offsets applied to the child style that produced this
            // frame; captured before setting the signal can trigger an
            // effect that changes them.
            observed_x_watch.set(applied_x_watch.get());
            observed_y_watch.set(applied_y_watch.get());
            seen_watch.set(true);
            let next = *frame_ref;
            if frame_signal.get_untracked() != next {
                frame_signal.set(next);
            }
        });
        self.children.push(WrapPanelEntry {
            element: placed.into_element(),
            offset_x,
            offset_y,
            frame,
            seen,
            observed_x,
            observed_y,
            is_last,
        });
        self
    }
}

/// WinUI's `WrapPanel`: a panel that wraps children into lines along its
/// orientation.
///
/// `children` adds them in declaration order through a [`WrapPanelBuilder`].
/// `WrapPanel` has no focus, keyboard handling, template or animation of its
/// own: interactive children keep their own behaviour, hit testing and
/// accessibility. Changes to orientation, spacing, padding, items stretch and
/// background apply immediately.
///
/// Horizontal panels measure children against the inner width and wrap left
/// to right, lining rows up top to bottom with `LineSpacing`; vertical
/// panels wrap top to bottom into columns placed left to right with
/// `LineSpacing`. In right-to-left layout rows and columns are mirrored.
/// Hidden children are skipped entirely and add no spacing. Overflowing
/// content is clipped to the panel bounds, matching WinUI's layout clip.
pub fn fluent_wrap_panel(
    settings: WrapPanelSettings,
    children: impl FnOnce(WrapPanelBuilder) -> WrapPanelBuilder,
) -> impl Styled + Accessible {
    let WrapPanelSettings {
        orientation,
        item_spacing,
        line_spacing,
        padding,
        items_stretch,
        background,
    } = settings;
    let builder = children(WrapPanelBuilder::with_items_stretch(items_stretch));
    let entries = builder.children;
    let count = entries.len();
    if let Some(last) = entries.last() {
        last.is_last.set(true);
    }

    let root_ref = element_ref();
    let rtl = root_ref.layout_rtl();

    let mut offset_x = Vec::with_capacity(count);
    let mut offset_y = Vec::with_capacity(count);
    let mut observed = Vec::with_capacity(count);
    for entry in &entries {
        offset_x.push(entry.offset_x);
        offset_y.push(entry.offset_y);
        observed.push(ObservedChild {
            frame: entry.frame,
            seen: entry.seen.clone(),
            applied_x: entry.observed_x.clone(),
            applied_y: entry.observed_y.clone(),
        });
    }

    let effect_signals: Vec<Signal<f32>> =
        offset_x.iter().chain(offset_y.iter()).copied().collect();
    effect(move || {
        let frames: Vec<ObservedFrame> = observed
            .iter()
            .map(|child| ObservedFrame {
                seen: child.seen.get(),
                frame: child.frame.get(),
                applied_x: child.applied_x.get(),
                applied_y: child.applied_y.get(),
            })
            .collect();
        let offsets = center_offsets(
            orientation.get(),
            rtl.get().unwrap_or(false),
            finite_or_zero(item_spacing.get()),
            &frames,
        );
        for (index, (x, y)) in offsets.into_iter().enumerate() {
            let key_x = &effect_signals[index];
            let key_y = &effect_signals[count + index];
            if key_x.get_untracked() != x {
                key_x.set(x);
            }
            if key_y.get_untracked() != y {
                key_y.set(y);
            }
        }
    });

    let mut root = view()
        .flex()
        .flex_none()
        .flex_wrap()
        .items_stretch()
        .content_start()
        .justify_start()
        .overflow_hidden()
        .element_ref(&root_ref)
        .state_inline_style(move || flex_direction_style(orientation.get()))
        .gap_x(move || {
            let horizontal = orientation.get() == WrapPanelOrientation::Horizontal;
            let spacing = if horizontal {
                item_spacing.get()
            } else {
                line_spacing.get()
            };
            px(finite_or_zero(spacing))
        })
        .gap_y(move || {
            let horizontal = orientation.get() == WrapPanelOrientation::Horizontal;
            let spacing = if horizontal {
                line_spacing.get()
            } else {
                item_spacing.get()
            };
            px(finite_or_zero(spacing))
        })
        .pt(move || px(non_negative(padding.get().top)))
        .pr(move || px(non_negative(padding.get().right)))
        .pb(move || px(non_negative(padding.get().bottom)))
        .pl(move || px(non_negative(padding.get().left)));
    if let Some(background) = background {
        root = root.bg(move || background.get());
    }
    root.children(entries.into_iter().map(|entry| entry.element))
}

/// The observed frame of one child plus the offsets applied for it.
struct ObservedChild {
    frame: Signal<Bounds<Points>>,
    seen: Rc<Cell<bool>>,
    applied_x: Rc<Cell<f32>>,
    applied_y: Rc<Cell<f32>>,
}

#[derive(Clone, Copy)]
struct ObservedFrame {
    seen: bool,
    frame: Bounds<Points>,
    applied_x: f32,
    applied_y: f32,
}

/// Inline style that sets `flexDirection` from a [`WrapPanelOrientation`].
fn flex_direction_style(orientation: WrapPanelOrientation) -> Style {
    let direction = match orientation {
        WrapPanelOrientation::Horizontal => "row",
        WrapPanelOrientation::Vertical => "column",
    };
    let value = StyleKey::FlexDirection
        .parse_value(StyleValue::Str(direction))
        .unwrap_or(PropertyValue::Default);
    Style::default().with(StyleKey::FlexDirection, value)
}

/// Finite spacing in DIPs; invalid values rest at `0`. Negative finite values
/// are kept because WinUI allows overlapping children and lines.
fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// Finite non-negative lengths; invalid or negative values rest at `0`.
fn non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Centered alignment offset of an ink size inside a line slot, snapped to
/// device pixels so fractional line origins do not feed rounding back into
/// the observed ink size; negative offsets (ink larger than slot) become 0.
fn centered_offset(slot: f32, ink: f32) -> f32 {
    let offset = (slot - ink) / 2.0;
    if offset > 0.0 {
        round_to_nearest_pixel(px(offset)).0
    } else {
        0.0
    }
}

/// Computes the cross-axis centering offsets for WinUI's default `Stretch`
/// alignment from the children's laid-out frames.
///
/// Children are grouped into lines by their main-axis start positions (which
/// already reflect CSS flex wrapping, hidden children and last-child
/// stretching). When consecutive starts are equal, the previous child's main
/// extent plus `item_spacing` and the child's cross-axis line position tell a
/// wrapped single-child line from a same-line sibling. Each line's cross slot
/// is the largest observed cross size in the line: auto-sized children are
/// stretched to that size by CSS flex, so their observed size exposes the
/// slot. Children that the child itself aligned away from the line's cross
/// start (NSH `.self_center()`, `.self_end()`, ...) keep that alignment; the
/// rest are centered like WinUI's `ComputeAlignmentOffset` for `Stretch`.
fn center_offsets(
    orientation: WrapPanelOrientation,
    rtl: bool,
    item_spacing: f32,
    frames: &[ObservedFrame],
) -> Vec<(f32, f32)> {
    let mut offsets = vec![(0.0_f32, 0.0_f32); frames.len()];
    let visible: Vec<usize> = (0..frames.len()).filter(|&i| frames[i].seen).collect();
    if visible.is_empty() {
        return offsets;
    }

    let main_start = |i: usize| -> f32 {
        let frame = frames[i].frame;
        match orientation {
            WrapPanelOrientation::Horizontal => {
                if rtl {
                    frame.origin.x.0 + frame.size.width.0
                } else {
                    frame.origin.x.0
                }
            }
            WrapPanelOrientation::Vertical => frame.origin.y.0,
        }
    };
    let cross_origin = |i: usize| -> f32 {
        match orientation {
            WrapPanelOrientation::Horizontal => frames[i].frame.origin.y.0 - frames[i].applied_y,
            WrapPanelOrientation::Vertical => frames[i].frame.origin.x.0 - frames[i].applied_x,
        }
    };
    let ink_cross = |i: usize| -> f32 {
        let size = frames[i].frame.size;
        match orientation {
            WrapPanelOrientation::Horizontal => size.height.0,
            WrapPanelOrientation::Vertical => size.width.0,
        }
    };
    let main_size = |i: usize| -> f32 {
        let size = frames[i].frame.size;
        match orientation {
            WrapPanelOrientation::Horizontal => size.width.0,
            WrapPanelOrientation::Vertical => size.height.0,
        }
    };
    let cross_leading = |i: usize| -> f32 {
        let origin = cross_origin(i);
        match orientation {
            WrapPanelOrientation::Horizontal => origin,
            WrapPanelOrientation::Vertical if rtl => origin + ink_cross(i),
            WrapPanelOrientation::Vertical => origin,
        }
    };

    let mut lines: Vec<Vec<usize>> = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    let mut previous_start = 0.0_f32;
    let mut previous_index = 0_usize;
    let mut line_cross_leading = 0.0_f32;
    for (position, &index) in visible.iter().enumerate() {
        let start = main_start(index);
        let cross = cross_leading(index);
        let new_line = if position == 0 {
            true
        } else {
            let reset = match orientation {
                WrapPanelOrientation::Horizontal if rtl => start > previous_start + LINE_TOLERANCE,
                WrapPanelOrientation::Horizontal => start < previous_start - LINE_TOLERANCE,
                WrapPanelOrientation::Vertical => start < previous_start - LINE_TOLERANCE,
            };
            // A line with one child and the line after it both start at the
            // same main-axis position. If the previous child's main extent
            // (plus ItemSpacing) should have advanced a same-line sibling,
            // or the next child sits on another cross-axis line, it wrapped.
            let same_start = (start - previous_start).abs() <= LINE_TOLERANCE;
            let advance = main_size(previous_index) + item_spacing;
            let cross_changed = (cross - line_cross_leading).abs() > LINE_TOLERANCE;
            reset || (same_start && (advance > LINE_TOLERANCE || cross_changed))
        };
        if new_line && !current.is_empty() {
            lines.push(std::mem::take(&mut current));
            line_cross_leading = cross;
        } else if current.is_empty() {
            line_cross_leading = cross;
        } else {
            line_cross_leading = match orientation {
                WrapPanelOrientation::Vertical if rtl => line_cross_leading.max(cross),
                _ => line_cross_leading.min(cross),
            };
        }
        current.push(index);
        previous_start = start;
        previous_index = index;
    }
    if !current.is_empty() {
        lines.push(current);
    }

    for line in lines {
        let slot = line.iter().map(|&i| ink_cross(i)).fold(0.0_f32, f32::max);
        let start = line
            .iter()
            .map(|&i| cross_origin(i))
            .fold(f32::INFINITY, f32::min);
        let end = line
            .iter()
            .map(|&i| cross_origin(i) + ink_cross(i))
            .fold(f32::NEG_INFINITY, f32::max);
        for index in line {
            let origin = cross_origin(index);
            let ink = ink_cross(index);
            let at_start = match orientation {
                WrapPanelOrientation::Horizontal => (origin - start).abs() <= START_EPSILON,
                WrapPanelOrientation::Vertical if rtl => {
                    (end - (origin + ink)).abs() <= START_EPSILON
                }
                WrapPanelOrientation::Vertical => (origin - start).abs() <= START_EPSILON,
            };
            if !at_start {
                continue;
            }
            let offset = centered_offset(slot, ink);
            match orientation {
                WrapPanelOrientation::Horizontal => offsets[index].1 = offset,
                // In right-to-left vertical layout CSS aligns the item to the
                // column's right edge; centering moves it left by the offset.
                WrapPanelOrientation::Vertical if rtl => offsets[index].0 = -offset,
                WrapPanelOrientation::Vertical => offsets[index].0 = offset,
            }
        }
    }
    offsets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::{TextBlockSettings, TextWrapping, fluent_text_block};
    use nsh_core::{
        ApproxTextEngine, Bounds, Color, Core, EventKind, EventPayload, MountItem, Points, Size,
        element::{JsEvent, LayoutDirection, Root},
        platform::Appearance,
    };
    use std::collections::HashMap;

    const EPSILON: f32 = 0.01;
    const WHITE: AdaptiveColor = AdaptiveColor::rgb(0xFFFFFF, 0xFFFFFF);

    #[derive(Clone, Copy, Debug)]
    struct StyleSample {
        background: Color,
        overflow_hidden: bool,
    }

    /// Accumulated mount state across incremental batches.
    #[derive(Default)]
    struct Tree {
        labels: HashMap<u32, String>,
        frames: HashMap<u32, Bounds<Points>>,
        styles: HashMap<u32, StyleSample>,
        children: HashMap<u32, Vec<u32>>,
        text_nodes: Vec<u32>,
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
                                overflow_hidden: style.overflow_hidden,
                            },
                        );
                    }
                    MountItem::Insert {
                        parent,
                        child,
                        before,
                    } => {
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
            self.frame_of(self.id(label))
        }

        fn style(&self, label: &str) -> StyleSample {
            self.styles
                .get(&self.id(label))
                .copied()
                .unwrap_or(StyleSample {
                    background: Color::rgba(0, 0, 0, 0),
                    overflow_hidden: false,
                })
        }

        fn first_text_in_subtree(&self, id: u32) -> Option<u32> {
            if self.text_nodes.contains(&id) {
                return Some(id);
            }
            self.children
                .get(&id)
                .into_iter()
                .flatten()
                .find_map(|child| self.first_text_in_subtree(*child))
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

    #[test]
    fn settings_defaults_and_spacing_sanitization_follow_winui() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let settings = WrapPanelSettings::new();
        assert_eq!(
            settings.orientation.get_untracked(),
            WrapPanelOrientation::Horizontal
        );
        assert_eq!(settings.item_spacing.get_untracked(), 0.0);
        assert_eq!(settings.line_spacing.get_untracked(), 0.0);
        assert_eq!(settings.padding.get_untracked(), Edges::all(0.0));
        assert_eq!(
            settings.items_stretch.get_untracked(),
            WrapPanelItemsStretch::None
        );
        assert!(settings.background.is_none());

        // Non-finite spacing rests at 0; finite negative spacing is kept.
        assert_eq!(finite_or_zero(f32::NAN), 0.0);
        assert_eq!(finite_or_zero(f32::INFINITY), 0.0);
        assert_eq!(finite_or_zero(-4.0), -4.0);
        // Padding and centering offsets are non-negative.
        assert_eq!(non_negative(-3.0), 0.0);
        assert_eq!(non_negative(f32::NAN), 0.0);
        assert_eq!(non_negative(5.0), 5.0);
    }

    fn block(
        label: &'static str,
        width: Option<f32>,
        height: Option<f32>,
        color: AdaptiveColor,
    ) -> impl Element + Styled {
        let mut element = view().label(label).bg(color);
        if let Some(width) = width {
            element = element.w(px(width));
        }
        if let Some(height) = height {
            element = element.h(px(height));
        }
        element
    }

    #[component]
    fn GallerySpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_wrap_panel(
                WrapPanelSettings::new()
                    .item_spacing(4.0_f32)
                    .line_spacing(4.0_f32),
                |wrap| {
                    wrap.child(block(
                        "Red",
                        Some(44.0),
                        Some(44.0),
                        AdaptiveColor::rgb(0xFF0000, 0xFF0000),
                    ))
                    .child(block(
                        "Blue",
                        Some(80.0),
                        Some(44.0),
                        AdaptiveColor::rgb(0x0000FF, 0x0000FF),
                    ))
                    .child(block(
                        "Green",
                        Some(44.0),
                        Some(44.0),
                        AdaptiveColor::rgb(0x008000, 0x008000),
                    ))
                    .child(block(
                        "Orange",
                        Some(60.0),
                        Some(44.0),
                        AdaptiveColor::rgb(0xFFA500, 0xFFA500),
                    ))
                },
            )
            .label("gallery")
            .w(px(132.0)),
        )
    }

    #[test]
    fn official_horizontal_sample_wraps_into_two_rows() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GallerySpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Width 132, item/line spacing 4:
        // row 1: Red 44 + 4 + Blue 80 = 128 <= 132;
        // row 2: Green 44 + 4 + Orange 60 = 108.
        assert_frame(&tree, "gallery", (0.0, 0.0, 132.0, 92.0));
        assert_frame(&tree, "Red", (0.0, 0.0, 44.0, 44.0));
        assert_frame(&tree, "Blue", (48.0, 0.0, 80.0, 44.0));
        assert_frame(&tree, "Green", (0.0, 48.0, 44.0, 44.0));
        assert_frame(&tree, "Orange", (48.0, 48.0, 60.0, 44.0));
        assert!(tree.style("gallery").overflow_hidden);
        assert!(!tree.animated);
    }

    #[component]
    fn StretchLastSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_wrap_panel(
                WrapPanelSettings::new()
                    .item_spacing(4.0_f32)
                    .line_spacing(4.0_f32)
                    .items_stretch(WrapPanelItemsStretch::Last),
                |wrap| {
                    wrap.child(block(
                        "Red",
                        Some(44.0),
                        Some(44.0),
                        AdaptiveColor::rgb(0xFF0000, 0xFF0000),
                    ))
                    .child(block(
                        "Blue",
                        Some(80.0),
                        Some(44.0),
                        AdaptiveColor::rgb(0x0000FF, 0x0000FF),
                    ))
                    .child(block(
                        "Green",
                        Some(44.0),
                        Some(44.0),
                        AdaptiveColor::rgb(0x008000, 0x008000),
                    ))
                    // No explicit width: it stretches to fill the line.
                    .child(block(
                        "Orange",
                        None,
                        Some(44.0),
                        AdaptiveColor::rgb(0xFFA500, 0xFFA500),
                    ))
                },
            )
            .label("stretch-last")
            .w(px(132.0)),
        )
    }

    #[test]
    fn items_stretch_last_fills_the_remaining_line_width() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<StretchLastSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "stretch-last", (0.0, 0.0, 132.0, 92.0));
        assert_frame(&tree, "Green", (0.0, 48.0, 44.0, 44.0));
        // 132 - (Green 44 + spacing 4) = 84.
        assert_frame(&tree, "Orange", (48.0, 48.0, 84.0, 44.0));
        assert!(!tree.animated);
    }

    #[component]
    fn SpacingSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_wrap_panel(
                WrapPanelSettings::new()
                    .item_spacing(10.0_f32)
                    .line_spacing(6.0_f32),
                |wrap| {
                    wrap.child(block("a", Some(40.0), Some(20.0), WHITE))
                        .child(block("b", Some(40.0), Some(20.0), WHITE))
                        .child(block("collapsed", Some(40.0), Some(20.0), WHITE).hidden())
                        .child(block("c", Some(40.0), Some(20.0), WHITE))
                        .child(block("d", Some(40.0), Some(20.0), WHITE))
                },
            )
            .label("spaced")
            .w(px(100.0)),
        )
    }

    #[test]
    fn hidden_children_are_skipped_without_spacing_and_lines_wrap() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<SpacingSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Visible children: 40 + 10 + 40 = 90 <= 100; the third would be 140,
        // so it wraps with LineSpacing 6. The hidden child adds no gap.
        assert_frame(&tree, "spaced", (0.0, 0.0, 100.0, 46.0));
        assert_frame(&tree, "a", (0.0, 0.0, 40.0, 20.0));
        assert_frame(&tree, "b", (50.0, 0.0, 40.0, 20.0));
        assert_frame(&tree, "c", (0.0, 26.0, 40.0, 20.0));
        assert_frame(&tree, "d", (50.0, 26.0, 40.0, 20.0));
        assert!(!tree.animated);
    }

    #[component]
    fn VerticalSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_wrap_panel(
                WrapPanelSettings::new()
                    .vertical()
                    .item_spacing(5.0_f32)
                    .line_spacing(7.0_f32),
                |wrap| {
                    wrap.child(block("first", Some(60.0), Some(40.0), WHITE))
                        .child(block("second", Some(50.0), Some(50.0), WHITE))
                        .child(block("third", Some(70.0), Some(30.0), WHITE))
                },
            )
            .label("vertical")
            .h(px(100.0)),
        )
    }

    #[test]
    fn vertical_orientation_wraps_columns_with_swapped_spacings_and_centering() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<VerticalSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Main axis is height: 40 + 5 + 50 = 95 <= 100; the 30-tall third
        // child would need 130, so it starts a new column 7 DIP to the right.
        // Column 1 is 60 wide: the 50-wide child is centered at x = 5; the
        // 70-wide third child defines its own 70-wide column.
        assert_frame(&tree, "vertical", (0.0, 0.0, 137.0, 100.0));
        assert_frame(&tree, "first", (0.0, 0.0, 60.0, 40.0));
        assert_frame(&tree, "second", (5.0, 45.0, 50.0, 50.0));
        assert_frame(&tree, "third", (67.0, 0.0, 70.0, 30.0));
        assert!(!tree.animated);
    }

    #[component]
    fn CenteringSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_wrap_panel(
                WrapPanelSettings::new()
                    .item_spacing(4.0_f32)
                    .line_spacing(4.0_f32),
                |wrap| {
                    wrap.child(block("tall", Some(40.0), Some(60.0), WHITE))
                        .child(block("short", Some(40.0), Some(20.0), WHITE))
                        .child(view().label("auto").w(px(40.0)).bg(WHITE))
                },
            )
            .label("centered")
            .w(px(132.0)),
        )
    }

    #[test]
    fn explicit_cross_sizes_are_centered_and_auto_children_stretch_in_the_row() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<CenteringSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // All three fit on one row of height 60 (the tallest child).
        assert_frame(&tree, "centered", (0.0, 0.0, 132.0, 60.0));
        assert_frame(&tree, "tall", (0.0, 0.0, 40.0, 60.0));
        // 20 DIP tall inside the 60 DIP row: centered at y = 20.
        assert_frame(&tree, "short", (44.0, 20.0, 40.0, 20.0));
        // Auto-sized child stretches across the row's cross size.
        assert_frame(&tree, "auto", (88.0, 0.0, 40.0, 60.0));
        assert!(!tree.animated);
    }

    #[component]
    fn WrappingTextSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_wrap_panel(WrapPanelSettings::new(), |wrap| {
                wrap.child(fluent_text_block(
                    "A long wrapping sentence in a horizontal WrapPanel wraps at the panel width and then another child wraps below it",
                    TextBlockSettings::new().wrapping(TextWrapping::Wrap),
                ))
                .child(block("after-text", Some(30.0), Some(20.0), WHITE))
            })
            .label("text-panel")
            .w(px(100.0)),
        )
    }

    #[test]
    fn wrapping_text_is_clamped_to_the_panel_inner_width() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<WrappingTextSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        let panel = tree.id("text-panel");
        let text = tree
            .first_text_in_subtree(panel)
            .expect("wrapped text node");
        let (_, _, width, height) = xywh(&tree.frame_of(text));
        assert!(
            width <= 100.0 + EPSILON,
            "wrapping text must stay within the panel inner width, got {width}"
        );
        assert!(
            height > 30.0,
            "wrapping text must wrap onto several lines, got height {height}"
        );
        let after = xywh(&tree.frame("after-text"));
        assert!(
            after.1 >= height - EPSILON,
            "the next child must be on a later line: {after:?}, text height {height}"
        );
        assert!(!tree.animated);
    }

    #[component]
    fn ChromeSpecimen() -> impl IntoElement {
        fluent_wrap_panel(
            WrapPanelSettings::new()
                .padding(Edges {
                    top: 2.0,
                    right: 6.0,
                    bottom: 8.0,
                    left: 4.0,
                })
                .line_spacing(4.0_f32)
                .background(AdaptiveColor::rgb(0x112233, 0xAABBCC)),
            |wrap| {
                wrap.child(block("chrome-a", Some(50.0), Some(20.0), WHITE))
                    .child(block("chrome-b", Some(50.0), Some(20.0), WHITE))
            },
        )
        .label("chrome")
        .w(px(120.0))
    }

    #[test]
    fn padding_and_background_apply_around_the_wrap_panel() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ChromeSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Inner width = 120 - 4 - 6 = 110: two 50 DIP children fit with the
        // default 0 item spacing; padding offsets start at (4, 2).
        assert_frame(&tree, "chrome", (0.0, 0.0, 120.0, 30.0));
        assert_frame(&tree, "chrome-a", (4.0, 2.0, 50.0, 20.0));
        assert_frame(&tree, "chrome-b", (54.0, 2.0, 50.0, 20.0));
        assert_eq!(
            tree.style("chrome").background,
            Color::rgba(0x11, 0x22, 0x33, 255)
        );

        core.set_appearance(Appearance::Dark);
        flush(&mut core, &mut tree);
        assert_eq!(
            tree.style("chrome").background,
            Color::rgba(0xAA, 0xBB, 0xCC, 255)
        );
        assert!(!tree.animated);
    }

    #[component]
    fn EmptySpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(fluent_wrap_panel(WrapPanelSettings::new(), |wrap| wrap).label("empty"))
            .child(
                fluent_wrap_panel(
                    WrapPanelSettings::new()
                        .padding_all(5.0_f32)
                        .item_spacing(10.0_f32),
                    |wrap| wrap,
                )
                .label("empty-padded"),
            )
            .child(
                fluent_wrap_panel(WrapPanelSettings::new().padding_all(5.0_f32), |wrap| {
                    wrap.child(view().label("all-hidden").w(px(30.0)).h(px(20.0)).hidden())
                })
                .label("empty-hidden"),
            )
    }

    #[test]
    fn empty_and_all_hidden_panels_size_to_padding() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<EmptySpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "empty", (0.0, 0.0, 0.0, 0.0));
        assert_frame(&tree, "empty-padded", (0.0, 0.0, 10.0, 10.0));
        assert_frame(&tree, "empty-hidden", (0.0, 10.0, 10.0, 10.0));
        assert!(!tree.animated);
    }

    #[component]
    fn RtlSpecimen() -> impl IntoElement {
        view()
            .direction(LayoutDirection::Rtl)
            .w(px(300.0))
            .h(px(300.0))
            .child(
                fluent_wrap_panel(
                    WrapPanelSettings::new()
                        .item_spacing(4.0_f32)
                        .line_spacing(4.0_f32),
                    |wrap| {
                        wrap.child(block("rtl-red", Some(44.0), Some(44.0), WHITE))
                            .child(block("rtl-blue", Some(80.0), Some(44.0), WHITE))
                            .child(block("rtl-green", Some(44.0), Some(44.0), WHITE))
                            .child(block("rtl-orange", Some(60.0), Some(44.0), WHITE))
                    },
                )
                .label("rtl-horizontal")
                .w(px(132.0)),
            )
            .child(
                fluent_wrap_panel(
                    WrapPanelSettings::new()
                        .vertical()
                        .item_spacing(5.0_f32)
                        .line_spacing(7.0_f32),
                    |wrap| {
                        wrap.child(block("v-first", Some(60.0), Some(40.0), WHITE))
                            .child(block("v-second", Some(50.0), Some(50.0), WHITE))
                            .child(block("v-third", Some(70.0), Some(30.0), WHITE))
                    },
                )
                .label("rtl-vertical")
                .h(px(100.0)),
            )
    }

    #[test]
    fn rtl_mirrors_horizontal_rows_and_vertical_columns() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<RtlSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Horizontal: first row right to left (Red at the right edge of the
        // 132 DIP panel, Blue to its left), second row mirrored as well.
        assert_frame(&tree, "rtl-red", (88.0, 0.0, 44.0, 44.0));
        assert_frame(&tree, "rtl-blue", (4.0, 0.0, 80.0, 44.0));
        assert_frame(&tree, "rtl-green", (88.0, 48.0, 44.0, 44.0));
        assert_frame(&tree, "rtl-orange", (24.0, 48.0, 60.0, 44.0));

        // Vertical: the parent stretches the panel to 300 DIP wide. The
        // first column sits at the right edge (cross axis), the second
        // column 7 DIP to its left; children in a column stay top to bottom
        // and the 50-wide child is centered in the 60-wide column.
        assert_frame(&tree, "rtl-vertical", (0.0, 92.0, 300.0, 100.0));
        assert_frame(&tree, "v-first", (240.0, 0.0, 60.0, 40.0));
        assert_frame(&tree, "v-second", (245.0, 45.0, 50.0, 50.0));
        assert_frame(&tree, "v-third", (163.0, 0.0, 70.0, 30.0));
        assert!(!tree.animated);
    }

    #[component]
    fn ReactiveSpecimen() -> impl IntoElement {
        let orientation = signal(WrapPanelOrientation::Horizontal);
        let item_spacing = signal(4.0_f32);
        let line_spacing = signal(4.0_f32);
        let warm = signal(true);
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
                fluent_wrap_panel(
                    WrapPanelSettings::new()
                        .orientation(orientation)
                        .item_spacing(item_spacing)
                        .line_spacing(line_spacing)
                        .padding_all(2.0_f32)
                        .background(background),
                    |wrap| {
                        wrap.child(block("r-red", Some(44.0), Some(44.0), WHITE))
                            .child(block("r-blue", Some(80.0), Some(44.0), WHITE))
                            .child(block("r-green", Some(44.0), Some(44.0), WHITE))
                            .child(block("r-orange", Some(60.0), Some(44.0), WHITE))
                    },
                )
                .label("reactive")
                .w(px(136.0))
                .h(px(100.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Restyle")
                    .on_press(move || {
                        orientation.set(WrapPanelOrientation::Vertical);
                        item_spacing.set(0.0);
                        line_spacing.set(6.0);
                        warm.set(false);
                    }),
            )
    }

    #[test]
    fn reactive_properties_reflow_immediately_without_animation() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ReactiveSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Padding 2, inner width 132: row 1 Red 44 + 4 + Blue 80 = 128,
        // row 2 Green 44 + 4 + Orange 60 = 108.
        assert_frame(&tree, "reactive", (0.0, 0.0, 136.0, 100.0));
        assert_frame(&tree, "r-red", (2.0, 2.0, 44.0, 44.0));
        assert_frame(&tree, "r-blue", (50.0, 2.0, 80.0, 44.0));
        assert_frame(&tree, "r-green", (2.0, 50.0, 44.0, 44.0));
        assert_frame(&tree, "r-orange", (50.0, 50.0, 60.0, 44.0));
        assert_eq!(
            tree.style("reactive").background,
            Color::rgba(255, 0, 0, 255)
        );
        assert!(!tree.animated);

        let restyle = tree.id("Restyle");
        assert!(core.component_event(restyle, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);

        assert_eq!(
            tree.style("reactive").background,
            Color::rgba(0, 0, 255, 255)
        );
        assert!(!tree.animated);
        // Vertical, item spacing 0, line spacing 6, height 100, padding 2:
        // column 1 Red (y 2, centered in the 80-wide column at x = 2 + 18)
        // and Blue (y 46), column 2 at x = 2 + 80 + 6 = 88 with Green
        // (y 2) centered in the 60-wide column (x = 88 + 8) and Orange
        // (y 46, explicit 60).
        assert_frame(&tree, "r-red", (20.0, 2.0, 44.0, 44.0));
        assert_frame(&tree, "r-blue", (2.0, 46.0, 80.0, 44.0));
        assert_frame(&tree, "r-green", (96.0, 2.0, 44.0, 44.0));
        assert_frame(&tree, "r-orange", (88.0, 46.0, 60.0, 44.0));

        core.set_appearance(Appearance::Dark);
        flush(&mut core, &mut tree);
        assert_eq!(
            tree.style("reactive").background,
            Color::rgba(255, 255, 0, 255)
        );
        assert!(
            !tree.animated,
            "reactive layout, style and appearance changes must not animate"
        );
    }

    #[component]
    fn WidthSpecimen() -> impl IntoElement {
        let width = signal(132.0_f32);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_wrap_panel(
                    WrapPanelSettings::new()
                        .item_spacing(4.0_f32)
                        .line_spacing(4.0_f32),
                    |wrap| {
                        wrap.child(block("w-red", Some(44.0), Some(44.0), WHITE))
                            .child(block("w-blue", Some(80.0), Some(44.0), WHITE))
                            .child(block("w-green", Some(44.0), Some(44.0), WHITE))
                    },
                )
                .label("width-panel")
                .w(move || px(width.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Narrow")
                    .on_press(move || width.set(100.0)),
            )
    }

    #[test]
    fn narrowing_the_panel_rewraps_children_without_animation() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<WidthSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "width-panel", (0.0, 0.0, 132.0, 92.0));
        assert_frame(&tree, "w-blue", (48.0, 0.0, 80.0, 44.0));
        assert_frame(&tree, "w-green", (0.0, 48.0, 44.0, 44.0));

        let narrow = tree.id("Narrow");
        assert!(core.component_event(narrow, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);

        // Width 100: Red fits alone, Blue (80) wraps to row 2, Green to row 3.
        assert_frame(&tree, "width-panel", (0.0, 0.0, 100.0, 140.0));
        assert_frame(&tree, "w-red", (0.0, 0.0, 44.0, 44.0));
        assert_frame(&tree, "w-blue", (0.0, 48.0, 80.0, 44.0));
        assert_frame(&tree, "w-green", (0.0, 96.0, 44.0, 44.0));
        assert!(!tree.animated);
    }

    #[component]
    fn NegativeSpacingSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_wrap_panel(
                WrapPanelSettings::new()
                    .item_spacing(-6.0_f32)
                    .line_spacing(-4.0_f32),
                |wrap| {
                    wrap.child(block("n-a", Some(40.0), Some(20.0), WHITE))
                        .child(block("n-b", Some(40.0), Some(20.0), WHITE))
                        .child(block("n-c", Some(40.0), Some(20.0), WHITE))
                },
            )
            .label("negative")
            .w(px(100.0)),
        )
    }

    #[test]
    fn negative_spacing_overlaps_children_and_lines() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<NegativeSpacingSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // 40 - 6 + 40 = 74; the third child would end at 108 > 100, so it
        // wraps to a row 4 DIP above the first row's bottom edge.
        assert_frame(&tree, "negative", (0.0, 0.0, 100.0, 36.0));
        assert_frame(&tree, "n-a", (0.0, 0.0, 40.0, 20.0));
        assert_frame(&tree, "n-b", (34.0, 0.0, 40.0, 20.0));
        assert_frame(&tree, "n-c", (0.0, 16.0, 40.0, 20.0));
        assert!(!tree.animated);
    }

    #[component]
    fn OversizedChildSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_wrap_panel(WrapPanelSettings::new().item_spacing(4.0_f32), |wrap| {
                wrap.child(block("big", Some(200.0), Some(20.0), WHITE))
                    .child(block("next", Some(30.0), Some(20.0), WHITE))
            })
            .label("oversized")
            .w(px(100.0)),
        )
    }

    #[test]
    fn oversized_children_shrink_to_the_line_and_wrap_following_children() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<OversizedChildSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // WinUI measures the 200 DIP child against the 100 DIP inner width
        // and clamps its desired width to 100; the next child then wraps.
        assert_frame(&tree, "oversized", (0.0, 0.0, 100.0, 40.0));
        assert_frame(&tree, "big", (0.0, 0.0, 100.0, 20.0));
        assert_frame(&tree, "next", (0.0, 20.0, 30.0, 20.0));
        assert!(!tree.animated);
    }

    #[component]
    fn ChildAlignmentSpecimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_wrap_panel(
                WrapPanelSettings::new()
                    .item_spacing(4.0_f32)
                    .line_spacing(4.0_f32),
                |wrap| {
                    wrap.child(block("align-tall", Some(40.0), Some(60.0), WHITE))
                        .child(block("align-end", Some(40.0), Some(20.0), WHITE).self_end())
                        .child(view().label("align-auto").w(px(40.0)).bg(WHITE))
                },
            )
            .label("child-alignment")
            .w(px(132.0)),
        )
    }

    #[test]
    fn child_specified_alignment_is_preserved_while_default_children_center() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ChildAlignmentSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "child-alignment", (0.0, 0.0, 132.0, 60.0));
        assert_frame(&tree, "align-tall", (0.0, 0.0, 40.0, 60.0));
        // `.self_end()` keeps the child at the row's bottom edge; the panel
        // must not add its default Stretch centering offset.
        assert_frame(&tree, "align-end", (44.0, 40.0, 40.0, 20.0));
        assert_frame(&tree, "align-auto", (88.0, 0.0, 40.0, 60.0));
        assert!(!tree.animated);
    }

    #[component]
    fn ReactiveStretchSpecimen() -> impl IntoElement {
        let stretch = signal(WrapPanelItemsStretch::None);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_wrap_panel(
                    WrapPanelSettings::new()
                        .item_spacing(4.0_f32)
                        .line_spacing(4.0_f32)
                        .items_stretch(stretch),
                    |wrap| {
                        wrap.child(block("s-red", Some(44.0), Some(44.0), WHITE))
                            .child(block("s-blue", Some(80.0), Some(44.0), WHITE))
                            .child(block("s-green", Some(44.0), Some(44.0), WHITE))
                            .child(block("s-flex", None, Some(44.0), WHITE))
                    },
                )
                .label("stretch-reactive")
                .w(px(132.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Stretch on")
                    .on_press(move || stretch.set(WrapPanelItemsStretch::Last)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Stretch off")
                    .on_press(move || stretch.set(WrapPanelItemsStretch::None)),
            )
    }

    #[test]
    fn reactive_items_stretch_last_toggles_without_animation() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ReactiveStretchSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "stretch-reactive", (0.0, 0.0, 132.0, 92.0));
        assert_frame(&tree, "s-flex", (48.0, 48.0, 0.0, 44.0));
        assert!(!tree.animated);

        let on = tree.id("Stretch on");
        assert!(core.component_event(on, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "s-flex", (48.0, 48.0, 84.0, 44.0));
        assert!(!tree.animated);

        let off = tree.id("Stretch off");
        assert!(core.component_event(off, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "s-flex", (48.0, 48.0, 0.0, 44.0));
        assert!(!tree.animated);
    }

    #[component]
    fn AvailabilitySpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                // A horizontal row does not constrain the WrapPanel's width:
                // all children stay on one line and the panel overflows.
                view().flex_row().items_start().w(px(200.0)).child(
                    fluent_wrap_panel(WrapPanelSettings::new().item_spacing(4.0_f32), |wrap| {
                        wrap.child(block("u-a", Some(120.0), Some(20.0), WHITE))
                            .child(block("u-b", Some(120.0), Some(20.0), WHITE))
                    })
                    .label("unbounded-panel"),
                ),
            )
            .child(
                // A stretched column slot gives the auto-width panel a 132
                // DIP width to wrap against.
                view().flex_col().w(px(132.0)).child(
                    fluent_wrap_panel(
                        WrapPanelSettings::new()
                            .item_spacing(4.0_f32)
                            .line_spacing(4.0_f32),
                        |wrap| {
                            wrap.child(block("b-a", Some(44.0), Some(44.0), WHITE))
                                .child(block("b-b", Some(80.0), Some(44.0), WHITE))
                                .child(block("b-c", Some(44.0), Some(44.0), WHITE))
                                .child(block("b-d", Some(60.0), Some(44.0), WHITE))
                        },
                    )
                    .label("bounded-panel"),
                ),
            )
    }

    #[test]
    fn wraps_only_when_the_available_main_space_is_limited() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AvailabilitySpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Unconstrained in a horizontal row: one line, no trailing
        // ItemSpacing (120 + 4 + 120 = 244).
        assert_frame(&tree, "unbounded-panel", (0.0, 0.0, 244.0, 20.0));
        assert_frame(&tree, "u-a", (0.0, 0.0, 120.0, 20.0));
        assert_frame(&tree, "u-b", (124.0, 0.0, 120.0, 20.0));

        // Stretched to the 132 DIP column: the official sample wraps into
        // two rows.
        // Frames are relative to each parent: the second parent row sits at
        // y = 20 below the first row, and the panel fills it from y = 0.
        assert_frame(&tree, "bounded-panel", (0.0, 0.0, 132.0, 92.0));
        assert_frame(&tree, "b-a", (0.0, 0.0, 44.0, 44.0));
        assert_frame(&tree, "b-b", (48.0, 0.0, 80.0, 44.0));
        assert_frame(&tree, "b-c", (0.0, 48.0, 44.0, 44.0));
        assert_frame(&tree, "b-d", (48.0, 48.0, 60.0, 44.0));
        assert!(!tree.animated);
    }

    #[component]
    fn SingleChildLinesSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_wrap_panel(WrapPanelSettings::new(), |wrap| {
                    wrap.child(block("single-a", Some(80.0), Some(20.0), WHITE))
                        .child(block("single-b", Some(80.0), Some(100.0), WHITE))
                })
                .label("single-horizontal")
                .w(px(100.0)),
            )
            .child(
                fluent_wrap_panel(WrapPanelSettings::new().vertical(), |wrap| {
                    wrap.child(block("v-single-a", Some(20.0), Some(80.0), WHITE))
                        .child(block("v-single-b", Some(100.0), Some(80.0), WHITE))
                })
                .label("single-vertical")
                .h(px(100.0)),
            )
    }

    #[test]
    fn single_child_lines_do_not_share_centering_when_starts_match() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<SingleChildLinesSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Width 100: A fills row 1, B wraps to row 2. Both start at x = 0,
        // but A's row is only 20 tall and B's 100 tall; A must stay at y = 0.
        assert_frame(&tree, "single-horizontal", (0.0, 0.0, 100.0, 120.0));
        assert_frame(&tree, "single-a", (0.0, 0.0, 80.0, 20.0));
        assert_frame(&tree, "single-b", (0.0, 20.0, 80.0, 100.0));

        // Height 100: A fills column 1, B wraps to column 2. Both start at
        // y = 0; A's column is 20 wide and B's 100 wide, so A stays at x = 0.
        assert_frame(&tree, "single-vertical", (0.0, 120.0, 120.0, 100.0));
        assert_frame(&tree, "v-single-a", (0.0, 0.0, 20.0, 80.0));
        assert_frame(&tree, "v-single-b", (20.0, 0.0, 100.0, 80.0));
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
            fluent_wrap_panel(WrapPanelSettings::new().item_spacing(4.0_f32), |wrap| {
                let child_ref = element_ref();
                wrap.child(
                    view()
                        .label("kept")
                        .bg(WHITE)
                        .w(px(40.0))
                        .h(px(20.0))
                        .element_ref(&child_ref)
                        .on_layout(move |_: &Bounds<Points>| {
                            KEPT_CHILD_LAYOUT_CALLS.with(|calls| calls.set(calls.get() + 1));
                            KEPT_CHILD_NODE.with(|node| node.set(child_ref.node()));
                        }),
                )
                .child(block("neighbor", Some(40.0), Some(20.0), WHITE))
            })
            .label("refs")
            .w(px(100.0)),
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

        assert_frame(&tree, "refs", (0.0, 0.0, 100.0, 20.0));
        assert_frame(&tree, "kept", (0.0, 0.0, 40.0, 20.0));
        assert_frame(&tree, "neighbor", (44.0, 0.0, 40.0, 20.0));
        assert!(!tree.animated);
    }
}
