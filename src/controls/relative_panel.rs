//! WinUI's `RelativePanel`: positions children by the attached sibling and
//! panel constraints `LeftOf`, `Above`, `RightOf`, `Below`, `AlignLeftWith`,
//! `AlignTopWith`, `AlignRightWith`, `AlignBottomWith`,
//! `AlignHorizontalCenterWith`, `AlignVerticalCenterWith`, their
//! `…WithPanel` counterparts, and the panel's `Padding`, `BorderBrush`,
//! `BorderThickness`, `CornerRadius` and `Background`.
//!
//! `RelativePanel` is a `Panel`, not a `Control`: plain WinUI
//! `RelativePanel` has no template, visual states, focus handling or
//! animation of its own. Its layout comes from `RPGraph` / `RPNode` in
//! `RelativePanel.cpp` and `RPGraph.cpp`: a graph of dependency chains is
//! resolved horizontally and vertically, every child is measured against the
//! span its constraints leave it, and arranged by anchoring it to those
//! constraints. This module ports that graph solver and drives it from NSH
//! layout: each child sits in an absolutely positioned slot whose frame the
//! solver computes, and the panel's own desired size is carried by a hidden
//! in-flow sizer.
//!
//! ```ignore
//! use fluent_nsh::controls::{RelativePanelSettings, fluent_relative_panel};
//!
//! let panel = fluent_relative_panel(RelativePanelSettings::new(), |panel| {
//!     panel
//!         .child("red", rectangle)
//!         .child("blue", rectangle).right_of("red")
//!         .child("green", rectangle).align_right_with_panel(true)
//!         .child("yellow", rectangle)
//!             .align_horizontal_center_with("green")
//!             .below("green")
//! })
//! .w(px(300.0));
//! ```

use std::collections::HashMap;

use nsh_core::element::{AnyElement, Element, Memo, Style, Styled, watch_measure};
use nsh_core::prelude::*;
use nsh_core::{StyleKey, StyleValue};

/// The maximum magnitude WinUI documents for `UIElement.ZIndex` (exposed
/// through [`RelativeConstraints::z_index`] as the panel children's
/// equivalent of `Canvas.ZIndex`).
const Z_INDEX_LIMIT: i32 = 1_000_000;

/// Tolerance under which a measured child size counts as unchanged: keeps
/// the measure → desired-size feedback from re-committing for float noise.
const SIZE_EPSILON: f32 = 0.05;

/// Appearance and layout settings of a [`fluent_relative_panel`].
///
/// Padding, borders, corners and background are reactive and follow signals,
/// memos and appearance changes. As on WinUI's `RelativePanel`, all of them
/// default to zero or `None`; the panel's width, height, alignment, opacity
/// and similar geometry are the returned element's own style and stay
/// settable with [`Styled`].
#[derive(Clone, Copy, Debug, Default)]
pub struct RelativePanelSettings {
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

impl RelativePanelSettings {
    /// The default settings: no padding, border, corner radius or background.
    pub fn new() -> Self {
        Self::default()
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

/// The attached constraints of one child of a [`fluent_relative_panel`].
///
/// The ten sibling constraints mirror WinUI's attached properties and name
/// another child of the same panel: `LeftOf`, `Above`, `RightOf`, `Below`,
/// `AlignLeftWith`, `AlignTopWith`, `AlignRightWith`, `AlignBottomWith`,
/// `AlignHorizontalCenterWith` and `AlignVerticalCenterWith`. An empty,
/// unknown or self-referencing name is ignored (WinUI throws
/// `InvalidOperationException`); a constraint cycle is broken by dropping
/// the edge that closes the cycle in WinUI's dependency order (WinUI throws
/// `AG_E_RELATIVEPANEL_CIRCULAR_DEP`).
///
/// The six boolean `…_with_panel` constraints align a child with the panel's
/// inner edge or center; they default to `false` like WinUI. `z_index` is an
/// extension, the equivalent of the `Canvas.ZIndex` attached property that
/// WinUI panels honor, and orders drawing and hit testing of overlapping
/// children; equal values keep declaration order.
#[derive(Clone, Copy, Debug, Default)]
pub struct RelativeConstraints {
    /// `RelativePanel.LeftOf`: the child's right edge is aligned with this
    /// sibling's left edge.
    pub left_of: Prop<Option<SharedString>>,
    /// `RelativePanel.Above`: the child's bottom edge is aligned with this
    /// sibling's top edge.
    pub above: Prop<Option<SharedString>>,
    /// `RelativePanel.RightOf`: the child's left edge is aligned with this
    /// sibling's right edge.
    pub right_of: Prop<Option<SharedString>>,
    /// `RelativePanel.Below`: the child's top edge is aligned with this
    /// sibling's bottom edge.
    pub below: Prop<Option<SharedString>>,
    /// `RelativePanel.AlignLeftWith`: aligns the child's left edge with this
    /// sibling's left edge.
    pub align_left_with: Prop<Option<SharedString>>,
    /// `RelativePanel.AlignTopWith`: aligns the child's top edge with this
    /// sibling's top edge.
    pub align_top_with: Prop<Option<SharedString>>,
    /// `RelativePanel.AlignRightWith`: aligns the child's right edge with
    /// this sibling's right edge.
    pub align_right_with: Prop<Option<SharedString>>,
    /// `RelativePanel.AlignBottomWith`: aligns the child's bottom edge with
    /// this sibling's bottom edge.
    pub align_bottom_with: Prop<Option<SharedString>>,
    /// `RelativePanel.AlignHorizontalCenterWith`: aligns the child's
    /// horizontal center with this sibling's horizontal center.
    pub align_horizontal_center_with: Prop<Option<SharedString>>,
    /// `RelativePanel.AlignVerticalCenterWith`: aligns the child's vertical
    /// center with this sibling's vertical center.
    pub align_vertical_center_with: Prop<Option<SharedString>>,
    /// `RelativePanel.AlignLeftWithPanel`: aligns the child's left edge with
    /// the panel's left inner edge.
    pub align_left_with_panel: Prop<bool>,
    /// `RelativePanel.AlignTopWithPanel`: aligns the child's top edge with
    /// the panel's top inner edge.
    pub align_top_with_panel: Prop<bool>,
    /// `RelativePanel.AlignRightWithPanel`: aligns the child's right edge
    /// with the panel's right inner edge.
    pub align_right_with_panel: Prop<bool>,
    /// `RelativePanel.AlignBottomWithPanel`: aligns the child's bottom edge
    /// with the panel's bottom inner edge.
    pub align_bottom_with_panel: Prop<bool>,
    /// `RelativePanel.AlignHorizontalCenterWithPanel`: centers the child
    /// horizontally in the panel.
    pub align_horizontal_center_with_panel: Prop<bool>,
    /// `RelativePanel.AlignVerticalCenterWithPanel`: centers the child
    /// vertically in the panel.
    pub align_vertical_center_with_panel: Prop<bool>,
    /// `Canvas.ZIndex`-style painting order (default `0`), clamped to
    /// WinUI's documented `±1,000,000` range. Reactive.
    pub z_index: Prop<i32>,
}

impl RelativeConstraints {
    /// No constraints: `z_index` `0`, all sibling names `None` and the panel
    /// flags `false`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `RelativePanel.LeftOf`. Reactive.
    pub fn left_of(mut self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.left_of = name.into();
        self
    }

    /// Sets `RelativePanel.Above`. Reactive.
    pub fn above(mut self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.above = name.into();
        self
    }

    /// Sets `RelativePanel.RightOf`. Reactive.
    pub fn right_of(mut self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.right_of = name.into();
        self
    }

    /// Sets `RelativePanel.Below`. Reactive.
    pub fn below(mut self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.below = name.into();
        self
    }

    /// Sets `RelativePanel.AlignLeftWith`. Reactive.
    pub fn align_left_with(mut self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.align_left_with = name.into();
        self
    }

    /// Sets `RelativePanel.AlignTopWith`. Reactive.
    pub fn align_top_with(mut self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.align_top_with = name.into();
        self
    }

    /// Sets `RelativePanel.AlignRightWith`. Reactive.
    pub fn align_right_with(mut self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.align_right_with = name.into();
        self
    }

    /// Sets `RelativePanel.AlignBottomWith`. Reactive.
    pub fn align_bottom_with(mut self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.align_bottom_with = name.into();
        self
    }

    /// Sets `RelativePanel.AlignHorizontalCenterWith`. Reactive.
    pub fn align_horizontal_center_with(
        mut self,
        name: impl Into<Prop<Option<SharedString>>>,
    ) -> Self {
        self.align_horizontal_center_with = name.into();
        self
    }

    /// Sets `RelativePanel.AlignVerticalCenterWith`. Reactive.
    pub fn align_vertical_center_with(
        mut self,
        name: impl Into<Prop<Option<SharedString>>>,
    ) -> Self {
        self.align_vertical_center_with = name.into();
        self
    }

    /// Sets `RelativePanel.AlignLeftWithPanel`. Reactive.
    pub fn align_left_with_panel(mut self, value: impl Into<Prop<bool>>) -> Self {
        self.align_left_with_panel = value.into();
        self
    }

    /// Sets `RelativePanel.AlignTopWithPanel`. Reactive.
    pub fn align_top_with_panel(mut self, value: impl Into<Prop<bool>>) -> Self {
        self.align_top_with_panel = value.into();
        self
    }

    /// Sets `RelativePanel.AlignRightWithPanel`. Reactive.
    pub fn align_right_with_panel(mut self, value: impl Into<Prop<bool>>) -> Self {
        self.align_right_with_panel = value.into();
        self
    }

    /// Sets `RelativePanel.AlignBottomWithPanel`. Reactive.
    pub fn align_bottom_with_panel(mut self, value: impl Into<Prop<bool>>) -> Self {
        self.align_bottom_with_panel = value.into();
        self
    }

    /// Sets `RelativePanel.AlignHorizontalCenterWithPanel`. Reactive.
    pub fn align_horizontal_center_with_panel(mut self, value: impl Into<Prop<bool>>) -> Self {
        self.align_horizontal_center_with_panel = value.into();
        self
    }

    /// Sets `RelativePanel.AlignVerticalCenterWithPanel`. Reactive.
    pub fn align_vertical_center_with_panel(mut self, value: impl Into<Prop<bool>>) -> Self {
        self.align_vertical_center_with_panel = value.into();
        self
    }

    /// Sets the painting order (`Canvas.ZIndex` equivalent). Reactive.
    pub fn z_index(mut self, value: impl Into<Prop<i32>>) -> Self {
        self.z_index = value.into();
        self
    }
}

struct PanelChild {
    name: SharedString,
    constraints: RelativeConstraints,
    element: AnyElement,
}

/// The child list of a [`fluent_relative_panel`].
///
/// Every child needs a name: constraints refer to siblings by name, the way
/// XAML refers to `x:Name`. Two children with the same name resolve
/// constraints to the first one, as WinUI does. The constraint setters on
/// the builder apply to the child added last, so a chain reads like the
/// sample's XAML:
///
/// ```ignore
/// panel
///     .child("red", red)
///     .child("blue", blue).right_of("red")
///     .child("green", green).align_right_with_panel(true)
/// ```
#[derive(Default)]
pub struct RelativePanelBuilder {
    children: Vec<PanelChild>,
}

impl RelativePanelBuilder {
    /// An empty child list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a child with the given name and no constraints.
    pub fn child<E>(self, name: impl Into<SharedString>, child: E) -> Self
    where
        E: Element + Styled,
    {
        self.child_with(name, RelativeConstraints::new(), child)
    }

    /// Adds a child with the given name and constraints.
    pub fn child_with<E>(
        mut self,
        name: impl Into<SharedString>,
        constraints: RelativeConstraints,
        child: E,
    ) -> Self
    where
        E: Element + Styled,
    {
        self.children.push(PanelChild {
            name: name.into(),
            constraints,
            element: child.into_element(),
        });
        self
    }

    fn last(mut self, update: impl FnOnce(RelativeConstraints) -> RelativeConstraints) -> Self {
        if let Some(last) = self.children.last_mut() {
            last.constraints = update(last.constraints);
        }
        self
    }

    /// Sets `RelativePanel.LeftOf` on the last child. Reactive.
    pub fn left_of(self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.last(|constraints| constraints.left_of(name))
    }

    /// Sets `RelativePanel.Above` on the last child. Reactive.
    pub fn above(self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.last(|constraints| constraints.above(name))
    }

    /// Sets `RelativePanel.RightOf` on the last child. Reactive.
    pub fn right_of(self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.last(|constraints| constraints.right_of(name))
    }

    /// Sets `RelativePanel.Below` on the last child. Reactive.
    pub fn below(self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.last(|constraints| constraints.below(name))
    }

    /// Sets `RelativePanel.AlignLeftWith` on the last child. Reactive.
    pub fn align_left_with(self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.last(|constraints| constraints.align_left_with(name))
    }

    /// Sets `RelativePanel.AlignTopWith` on the last child. Reactive.
    pub fn align_top_with(self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.last(|constraints| constraints.align_top_with(name))
    }

    /// Sets `RelativePanel.AlignRightWith` on the last child. Reactive.
    pub fn align_right_with(self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.last(|constraints| constraints.align_right_with(name))
    }

    /// Sets `RelativePanel.AlignBottomWith` on the last child. Reactive.
    pub fn align_bottom_with(self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.last(|constraints| constraints.align_bottom_with(name))
    }

    /// Sets `RelativePanel.AlignHorizontalCenterWith` on the last child.
    /// Reactive.
    pub fn align_horizontal_center_with(self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.last(|constraints| constraints.align_horizontal_center_with(name))
    }

    /// Sets `RelativePanel.AlignVerticalCenterWith` on the last child.
    /// Reactive.
    pub fn align_vertical_center_with(self, name: impl Into<Prop<Option<SharedString>>>) -> Self {
        self.last(|constraints| constraints.align_vertical_center_with(name))
    }

    /// Sets `RelativePanel.AlignLeftWithPanel` on the last child. Reactive.
    pub fn align_left_with_panel(self, value: impl Into<Prop<bool>>) -> Self {
        self.last(|constraints| constraints.align_left_with_panel(value))
    }

    /// Sets `RelativePanel.AlignTopWithPanel` on the last child. Reactive.
    pub fn align_top_with_panel(self, value: impl Into<Prop<bool>>) -> Self {
        self.last(|constraints| constraints.align_top_with_panel(value))
    }

    /// Sets `RelativePanel.AlignRightWithPanel` on the last child. Reactive.
    pub fn align_right_with_panel(self, value: impl Into<Prop<bool>>) -> Self {
        self.last(|constraints| constraints.align_right_with_panel(value))
    }

    /// Sets `RelativePanel.AlignBottomWithPanel` on the last child. Reactive.
    pub fn align_bottom_with_panel(self, value: impl Into<Prop<bool>>) -> Self {
        self.last(|constraints| constraints.align_bottom_with_panel(value))
    }

    /// Sets `RelativePanel.AlignHorizontalCenterWithPanel` on the last child.
    /// Reactive.
    pub fn align_horizontal_center_with_panel(self, value: impl Into<Prop<bool>>) -> Self {
        self.last(|constraints| constraints.align_horizontal_center_with_panel(value))
    }

    /// Sets `RelativePanel.AlignVerticalCenterWithPanel` on the last child.
    /// Reactive.
    pub fn align_vertical_center_with_panel(self, value: impl Into<Prop<bool>>) -> Self {
        self.last(|constraints| constraints.align_vertical_center_with_panel(value))
    }

    /// Sets the painting order of the last child. Reactive.
    pub fn z_index(self, value: impl Into<Prop<i32>>) -> Self {
        self.last(|constraints| constraints.z_index(value))
    }
}

/// WinUI's `RelativePanel`: a panel that lays out children from their
/// relative constraints.
///
/// `children` adds them in declaration order through a
/// [`RelativePanelBuilder`]. The panel has no focus, keyboard handling,
/// template or animation of its own: interactive children keep their own
/// behaviour, hit testing and accessibility.
///
/// The layout is WinUI's graph solver: each child is measured against the
/// span its constraints leave between the panel edges and its siblings'
/// arranged rects, then placed at its desired size, stretched when anchored
/// to both edges (or centered when anchored to the horizontal or vertical
/// center). The panel's desired size is the graph's accumulated desired
/// extent; children are clipped to their arranged slots and to the panel,
/// like WinUI's layout clip. A child whose own size is smaller than a
/// stretched slot stays at the slot's start instead of WinUI's center
/// alignment (the same deviation as [`fluent_grid`](crate::controls::fluent_grid)).
/// Positions are physical left/top and are not mirrored in right-to-left
/// layout.
///
/// The solver works from measured child sizes, so changing a child's content
/// (or a constraint it depends on) settles over NSH's commit rounds rather
/// than within a single CSS pass. On an axis the panel stretches a child
/// across (anchored on both sides), the child's desired size is the last one
/// measured before it was stretched; it feeds the panel's own desired size
/// but not the child's stretched slot. An axis left auto-sized is arranged at
/// the extent the solver asks for and lets wrapped content grow the panel; an
/// axis sized explicitly or stretched by a parent bounds its children to the
/// room available. Unknown, empty and self-referential names are ignored, and
/// a dependency cycle drops its conflicting back edges instead of failing.
/// [`RelativeConstraints::z_index`] is a stacking extension equivalent to
/// `Canvas.ZIndex`.
///
/// See `docs/controls/relative-panel.md` for parameters, deviations and the
/// no-animation evidence.
pub fn fluent_relative_panel(
    settings: RelativePanelSettings,
    children: impl FnOnce(RelativePanelBuilder) -> RelativePanelBuilder,
) -> impl Styled + Accessible {
    let RelativePanelSettings {
        padding,
        border_brush,
        border_thickness,
        corner_radius,
        background,
    } = settings;

    let builder = children(RelativePanelBuilder::new());
    let count = builder.children.len();
    let mut names = Vec::with_capacity(count);
    let mut constraints = Vec::with_capacity(count);
    let mut z_indices = Vec::with_capacity(count);
    let mut elements = Vec::with_capacity(count);
    for child in builder.children {
        names.push(child.name);
        constraints.push(child.constraints);
        z_indices.push(child.constraints.z_index);
        elements.push(child.element);
    }

    let mut initial_resolved: Vec<ResolvedConstraints> = constraints
        .iter()
        .enumerate()
        .map(|(index, constraint)| resolve_constraints(constraint, &names, index))
        .collect();
    break_cycles(&mut initial_resolved);
    let vertical_stretch: Vec<bool> = initial_resolved
        .iter()
        .map(|resolved| resolved.vertical.is_stretched())
        .collect();

    let outer = signal(Option::<(f32, f32)>::None);
    let desired_x: Vec<Signal<Option<f32>>> = (0..count).map(|_| signal(None::<f32>)).collect();
    let desired_y: Vec<Signal<Option<f32>>> = (0..count).map(|_| signal(None::<f32>)).collect();

    let layout_desired_x = desired_x.clone();
    let layout_desired_y = desired_y.clone();
    let layout: Memo<PanelLayout> = computed(move || {
        compute_layout(
            outer.get(),
            &layout_desired_x,
            &layout_desired_y,
            &constraints,
            &names,
            padding.get(),
            border_thickness.get(),
        )
    });

    let root_ref = element_ref();
    let slot_refs: Vec<ElementRef> = (0..count).map(|_| element_ref()).collect();

    watch_measure(
        move || root_ref.node(),
        move |measurement: &Measurement, _root: Size<Points>| {
            let width = measurement.frame.size.width.0;
            let height = measurement.frame.size.height.0;
            if !width.is_finite() || !height.is_finite() {
                return;
            }
            let next = (non_negative(width), non_negative(height));
            let changed = outer.with_untracked(|current| match current {
                Some((current_width, current_height)) => {
                    (current_width - next.0).abs() > SIZE_EPSILON
                        || (current_height - next.1).abs() > SIZE_EPSILON
                }
                None => true,
            });
            if changed {
                outer.set(Some(next));
            }
        },
    );

    for index in 0..count {
        let slot_ref = slot_refs[index];
        let desired_width = desired_x[index];
        let desired_height = desired_y[index];
        watch_measure(
            move || slot_ref.node(),
            move |measurement: &Measurement, _root: Size<Points>| {
                let child = layout.with_untracked(|current| current.children[index]);
                let width = measurement.frame.size.width.0;
                let height = measurement.frame.size.height.0;
                if child.width.is_none()
                    && width.is_finite()
                    && size_differs(desired_width.get_untracked(), width)
                {
                    desired_width.set(Some(non_negative(width)));
                }
                if child.height.is_none()
                    && height.is_finite()
                    && size_differs(desired_height.get_untracked(), height)
                {
                    desired_height.set(Some(non_negative(height)));
                }
            },
        );
    }

    let sizer = view()
        .invisible()
        .flex_none()
        .w(move || px(layout.with(|current| current.desired_width)))
        .h(move || px(layout.with(|current| current.desired_height)));

    let mut slots = Vec::with_capacity(count);
    for (index, element) in elements.into_iter().enumerate() {
        let z_index = z_indices[index];
        let slot_ref = slot_refs[index];
        // A vertically stretched slot uses a single-cell grid so an auto
        // height child fills the slot on both axes, like WinUI's arrange
        // rect. Other slots stack their content in a flex column: a fixed
        // width then crosses the child (wrapping text at its measure-rect
        // width), which a grid's intrinsic pass does not.
        let slot_base = if vertical_stretch[index] {
            view().absolute().grid()
        } else {
            view().absolute().flex_col()
        };
        let slot = slot_base
            .grid_template_columns("1fr")
            .grid_template_rows("1fr")
            .overflow_hidden()
            .z_index(move || clamp_z_index(z_index.get()))
            .element_ref(&slot_ref)
            .state_inline_style(move || {
                slot_inline_style(layout.with(|current| current.children[index]))
            })
            .child(element);
        slots.push(slot);
    }

    let content = view()
        .relative()
        .flex_col()
        .flex_grow(1.0)
        .child(sizer)
        .children(slots);

    let mut root = view()
        .element_ref(&root_ref)
        .flex_col()
        .items_stretch()
        .overflow_hidden()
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
        root = root.border_color(move || brush.get());
    } else {
        // WinUI paints nothing for a null BorderBrush; NSH's default border
        // colour is opaque, so reserve border widths with a clear brush.
        root = root.border_color(AdaptiveColor::TRANSPARENT);
    }
    if let Some(background) = background {
        root = root.bg(move || background.get());
    }
    root.child(content)
}

/// The inline style of one child's slot: its arranged origin, its fixed
/// size when stretched, or its auto size with the measure-rect bound.
fn slot_inline_style(child: ChildLayout) -> Style {
    let mut style = Style::default();
    style = with_length(
        style,
        StyleKey::Left,
        Length::from(px(sanitize_origin(child.left))),
    );
    style = with_length(
        style,
        StyleKey::Top,
        Length::from(px(sanitize_origin(child.top))),
    );
    style = with_slot_size(style, StyleKey::Width, child.width, child.unbounded_x);
    style = with_slot_size(style, StyleKey::Height, child.height, child.unbounded_y);
    style = with_max_length(style, StyleKey::MaxWidth, child.max_width);
    style = with_max_length(style, StyleKey::MaxHeight, child.max_height);
    style
}

fn with_length(style: Style, key: StyleKey, length: Length) -> Style {
    match key.length_value(length) {
        Ok(value) => style.with(key, value),
        Err(_) => style,
    }
}

/// `fixed` is a stretched slot's definite size; otherwise `max-content`
/// while the axis is unbounded (the bootstrap measure), or `auto`.
fn with_slot_size(style: Style, key: StyleKey, fixed: Option<f32>, unbounded: bool) -> Style {
    if let Some(size) = fixed {
        with_length(style, key, Length::from(px(non_negative(size))))
    } else if unbounded {
        match key.parse_value(StyleValue::Str("max-content")) {
            Ok(value) => style.with(key, value),
            Err(_) => style,
        }
    } else {
        style
    }
}

fn with_max_length(style: Style, key: StyleKey, max: Option<f32>) -> Style {
    match max {
        Some(size) => with_length(style, key, Length::from(px(non_negative(size)))),
        None => style,
    }
}

/// The solved layout of the panel: its desired inner size and one slot per
/// child, in declaration order.
#[derive(Clone, Debug, Default, PartialEq)]
struct PanelLayout {
    desired_width: f32,
    desired_height: f32,
    children: Vec<ChildLayout>,
}

/// One child's arranged slot in the content layer's coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ChildLayout {
    /// Offset of the slot from the content layer's origin.
    left: f32,
    /// Offset of the slot from the content layer's origin.
    top: f32,
    /// Definite width when the child is horizontally stretched or its
    /// measure-rect bound clamps the desired width; else `auto`.
    width: Option<f32>,
    /// Definite height when the child is vertically stretched, else `auto`.
    height: Option<f32>,
    /// Upper bound from the horizontal measure rect; `None` when unbounded
    /// or stretched.
    max_width: Option<f32>,
    /// Upper bound from the vertical measure rect; `None` when unbounded or
    /// stretched.
    max_height: Option<f32>,
    /// Measure width as `max-content` (available width not yet known).
    unbounded_x: bool,
    /// Measure height as `max-content` (available height not yet known).
    unbounded_y: bool,
}

/// Reads the child desired sizes and constraints, resolves the constraint
/// graph and solves both axes. Every signal and prop read here subscribes
/// the memo that owns it.
///
/// `outer` is the panel's measured border-box size. An axis is treated as
/// constrained only when that size differs from the natural size the solver
/// asks for (desired extent plus padding and border): an auto-sized panel
/// measures exactly that size and keeps measuring its children unbounded,
/// while a wider, narrower, taller or shorter panel (an explicit size or a
/// stretched parent) gives the graph a finite available size.
fn compute_layout(
    outer: Option<(f32, f32)>,
    desired_x: &[Signal<Option<f32>>],
    desired_y: &[Signal<Option<f32>>],
    constraints: &[RelativeConstraints],
    names: &[SharedString],
    padding: Edges<f32>,
    border: Edges<f32>,
) -> PanelLayout {
    let count = constraints.len();
    let mut desired_widths = vec![0.0_f32; count];
    let mut desired_heights = vec![0.0_f32; count];
    let mut ready = true;
    for index in 0..count {
        match desired_x[index].get() {
            Some(width) => desired_widths[index] = non_negative(width),
            None => ready = false,
        }
        match desired_y[index].get() {
            Some(height) => desired_heights[index] = non_negative(height),
            None => ready = false,
        }
    }

    let mut resolved: Vec<ResolvedConstraints> = constraints
        .iter()
        .enumerate()
        .map(|(index, constraint)| resolve_constraints(constraint, names, index))
        .collect();
    break_cycles(&mut resolved);
    let horizontal: Vec<AxisConstraints> = resolved.iter().map(|item| item.horizontal).collect();
    let vertical: Vec<AxisConstraints> = resolved.iter().map(|item| item.vertical).collect();

    // WinUI's CalculateDesiredSize depends only on the children's desired
    // sizes, not on the available size.
    let desired_width = calculate_desired(&horizontal, &desired_widths);
    let desired_height = calculate_desired(&vertical, &desired_heights);

    let inset_x = non_negative(border.left)
        + non_negative(border.right)
        + non_negative(padding.left)
        + non_negative(padding.right);
    let inset_y = non_negative(border.top)
        + non_negative(border.bottom)
        + non_negative(padding.top)
        + non_negative(padding.bottom);
    let (outer_width, outer_height) = outer.unwrap_or((0.0, 0.0));
    // Until the panel has laid out its content its measured box only holds
    // padding and border; that bootstrap size says nothing about whether the
    // axis is externally constrained.
    let constrained_x = ready
        && outer_width - inset_x > SIZE_EPSILON
        && (outer_width - (desired_width + inset_x)).abs() > SIZE_EPSILON;
    let constrained_y = ready
        && outer_height - inset_y > SIZE_EPSILON
        && (outer_height - (desired_height + inset_y)).abs() > SIZE_EPSILON;
    // An auto-sized axis is arranged at the extent the solver asks for, so
    // children keep their solved origins there but are not clamped to a
    // measure-rect bound: wrapped content may still grow the panel. A
    // constrained axis (explicit size or stretched parent) solves against
    // the room actually available.
    let width_available = if !ready {
        f32::INFINITY
    } else if constrained_x {
        non_negative(outer_width - inset_x)
    } else {
        desired_width
    };
    let height_available = if !ready {
        f32::INFINITY
    } else if constrained_y {
        non_negative(outer_height - inset_y)
    } else {
        desired_height
    };

    let horizontal_slots = solve_slots(&horizontal, &desired_widths, width_available);
    let vertical_slots = solve_slots(&vertical, &desired_heights, height_available);

    // WinUI's layout slot is `max(arrange + inner origin, 0)` in panel
    // coordinates; relative to the content layer that starts at the inner
    // origin, it is the value below.
    let inner_left = non_negative(border.left) + non_negative(padding.left);
    let inner_top = non_negative(border.top) + non_negative(padding.top);
    let children = (0..count)
        .map(|index| {
            let horizontal = horizontal_slots[index];
            let vertical = vertical_slots[index];
            ChildLayout {
                left: slot_inset(horizontal.origin, inner_left),
                top: slot_inset(vertical.origin, inner_top),
                // A bounded non-stretched width is definite rather than
                // `auto` + `max-width`: a grid measuring an `auto` track at
                // max-content does not re-wrap text once the maximum clamps
                // it, so the bound has to be the slot's used width.
                width: if constrained_x {
                    horizontal.fixed_size.or_else(|| {
                        horizontal
                            .max_size
                            .map(|max| desired_widths[index].min(max))
                    })
                } else {
                    // An auto-sized axis still stretches a child anchored on
                    // both sides to the span the solver found (e.g. aligned
                    // with both edges of a sibling); only the measure-rect
                    // bound is dropped so wrapped content can grow the panel.
                    horizontal.fixed_size
                },
                height: vertical.fixed_size,
                max_width: if constrained_x {
                    horizontal.max_size
                } else {
                    None
                },
                max_height: if constrained_y {
                    vertical.max_size
                } else {
                    None
                },
                unbounded_x: horizontal.unbounded,
                unbounded_y: vertical.unbounded,
            }
        })
        .collect();

    PanelLayout {
        desired_width,
        desired_height,
        children,
    }
}

fn slot_inset(origin: f32, inner: f32) -> f32 {
    (sanitize_origin(origin) + inner).max(0.0) - inner
}

/// Finite non-negative lengths; invalid or negative values rest at `0`.
fn non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// A finite coordinate; invalid values rest at `0`.
fn sanitize_origin(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn size_differs(current: Option<f32>, measured: f32) -> bool {
    match current {
        Some(current) => (current - measured).abs() > SIZE_EPSILON,
        None => true,
    }
}

/// `ZIndex` restricted to WinUI's documented range.
fn clamp_z_index(value: i32) -> i32 {
    value.clamp(-Z_INDEX_LIMIT, Z_INDEX_LIMIT)
}

// --- The constraint graph (RPGraph / RPNode) -------------------------------
//
// Horizontal and vertical resolution are independent in WinUI's algorithm,
// so the port runs the same axis code over the horizontal and vertical
// projections of the constraints; `start` is left/top, `end` is right/bottom,
// `position_after` is RightOf/Below, `position_before` is LeftOf/Above.

/// One axis's constraints of a single child, with sibling names already
/// resolved to child indices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct AxisConstraints {
    start_with_panel: bool,
    end_with_panel: bool,
    center_with_panel: bool,
    start_with: Option<usize>,
    end_with: Option<usize>,
    center_with: Option<usize>,
    /// RightOf (horizontal) / Below (vertical).
    position_after: Option<usize>,
    /// LeftOf (horizontal) / Above (vertical).
    position_before: Option<usize>,
}

impl AxisConstraints {
    /// `RPNode::IsLeftAnchored` / `IsTopAnchored`.
    fn is_start_anchored(self) -> bool {
        self.start_with_panel
            || self.start_with.is_some()
            || (self.position_after.is_some() && self.center_with.is_none())
    }

    /// `RPNode::IsRightAnchored` / `IsBottomAnchored`.
    fn is_end_anchored(self) -> bool {
        self.end_with_panel
            || self.end_with.is_some()
            || (self.position_before.is_some() && self.center_with.is_none())
    }

    /// `RPNode::IsHorizontalCenterAnchored` / `IsVerticalCenterAnchored`.
    fn is_center_anchored(self) -> bool {
        let panel_center = self.center_with_panel
            && !self.start_with_panel
            && !self.end_with_panel
            && self.start_with.is_none()
            && self.end_with.is_none()
            && self.position_before.is_none()
            && self.position_after.is_none();
        let neighbor_center = self.center_with.is_some()
            && !self.start_with_panel
            && !self.end_with_panel
            && self.start_with.is_none()
            && self.end_with.is_none();
        panel_center || neighbor_center
    }

    /// Anchored on both sides: the arrange rect spans the whole measure rect.
    fn is_stretched(self) -> bool {
        self.is_start_anchored() && self.is_end_anchored()
    }
}

/// The edges in `RPNode::MeasureNode`'s dependency order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    LeftOf,
    Above,
    RightOf,
    Below,
    AlignLeftWith,
    AlignTopWith,
    AlignRightWith,
    AlignBottomWith,
    AlignHorizontalCenterWith,
    AlignVerticalCenterWith,
}

const EDGES: [Edge; 10] = [
    Edge::LeftOf,
    Edge::Above,
    Edge::RightOf,
    Edge::Below,
    Edge::AlignLeftWith,
    Edge::AlignTopWith,
    Edge::AlignRightWith,
    Edge::AlignBottomWith,
    Edge::AlignHorizontalCenterWith,
    Edge::AlignVerticalCenterWith,
];

/// Both axes' resolved constraints of one child.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ResolvedConstraints {
    horizontal: AxisConstraints,
    vertical: AxisConstraints,
}

impl ResolvedConstraints {
    fn get(self, edge: Edge) -> Option<usize> {
        match edge {
            Edge::LeftOf => self.horizontal.position_before,
            Edge::Above => self.vertical.position_before,
            Edge::RightOf => self.horizontal.position_after,
            Edge::Below => self.vertical.position_after,
            Edge::AlignLeftWith => self.horizontal.start_with,
            Edge::AlignTopWith => self.vertical.start_with,
            Edge::AlignRightWith => self.horizontal.end_with,
            Edge::AlignBottomWith => self.vertical.end_with,
            Edge::AlignHorizontalCenterWith => self.horizontal.center_with,
            Edge::AlignVerticalCenterWith => self.vertical.center_with,
        }
    }

    fn set(&mut self, edge: Edge, value: Option<usize>) {
        match edge {
            Edge::LeftOf => self.horizontal.position_before = value,
            Edge::Above => self.vertical.position_before = value,
            Edge::RightOf => self.horizontal.position_after = value,
            Edge::Below => self.vertical.position_after = value,
            Edge::AlignLeftWith => self.horizontal.start_with = value,
            Edge::AlignTopWith => self.vertical.start_with = value,
            Edge::AlignRightWith => self.horizontal.end_with = value,
            Edge::AlignBottomWith => self.vertical.end_with = value,
            Edge::AlignHorizontalCenterWith => self.horizontal.center_with = value,
            Edge::AlignVerticalCenterWith => self.vertical.center_with = value,
        }
    }
}

/// Reads one child's constraint props (subscribing the caller) and resolves
/// sibling names to the first child with that name. Empty, unknown and
/// self-referencing names resolve to no constraint.
fn resolve_constraints(
    constraints: &RelativeConstraints,
    names: &[SharedString],
    self_index: usize,
) -> ResolvedConstraints {
    let lookup = |name: Option<SharedString>| resolve_name(name, names, self_index);
    ResolvedConstraints {
        horizontal: AxisConstraints {
            start_with_panel: constraints.align_left_with_panel.get(),
            end_with_panel: constraints.align_right_with_panel.get(),
            center_with_panel: constraints.align_horizontal_center_with_panel.get(),
            start_with: lookup(constraints.align_left_with.get()),
            end_with: lookup(constraints.align_right_with.get()),
            center_with: lookup(constraints.align_horizontal_center_with.get()),
            position_after: lookup(constraints.right_of.get()),
            position_before: lookup(constraints.left_of.get()),
        },
        vertical: AxisConstraints {
            start_with_panel: constraints.align_top_with_panel.get(),
            end_with_panel: constraints.align_bottom_with_panel.get(),
            center_with_panel: constraints.align_vertical_center_with_panel.get(),
            start_with: lookup(constraints.align_top_with.get()),
            end_with: lookup(constraints.align_bottom_with.get()),
            center_with: lookup(constraints.align_vertical_center_with.get()),
            position_after: lookup(constraints.below.get()),
            position_before: lookup(constraints.above.get()),
        },
    }
}

fn resolve_name(
    name: Option<SharedString>,
    names: &[SharedString],
    self_index: usize,
) -> Option<usize> {
    let name = name?;
    if name.is_empty() {
        return None;
    }
    let index = names.iter().position(|candidate| candidate == &name)?;
    (index != self_index).then_some(index)
}

/// Drops every edge that closes a dependency cycle, visiting children and
/// edges in WinUI's order: a node's edge to an ancestor still on the DFS
/// stack is the back edge. Self-references are cleared the same way.
/// Removing back edges leaves the graph acyclic for every pass below.
fn break_cycles(resolved: &mut [ResolvedConstraints]) {
    let mut state = vec![0_u8; resolved.len()];
    for start in 0..resolved.len() {
        if state[start] == 0 {
            visit_constraints(start, resolved, &mut state);
        }
    }
}

fn visit_constraints(node: usize, resolved: &mut [ResolvedConstraints], state: &mut [u8]) {
    state[node] = 1;
    for edge in EDGES {
        let Some(next) = resolved[node].get(edge) else {
            continue;
        };
        match state[next] {
            0 => visit_constraints(next, resolved, state),
            1 => resolved[node].set(edge, None),
            _ => {}
        }
    }
    state[node] = 2;
}

/// A rect along one axis: origin and extent, in content-layer coordinates.
#[derive(Clone, Copy, Debug, Default)]
struct Rect {
    origin: f32,
    size: f32,
}

/// The arranged slot of one child along one axis.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct AxisSlot {
    /// Arrange origin (or measure origin when unbounded).
    origin: f32,
    /// Definite slot size when stretched.
    fixed_size: Option<f32>,
    /// Upper bound on the slot's auto size, from the measure rect.
    max_size: Option<f32>,
    /// The axis had no finite available size: measure as `max-content`.
    unbounded: bool,
}

impl AxisSlot {
    fn unbounded() -> Self {
        Self {
            origin: 0.0,
            fixed_size: None,
            max_size: None,
            unbounded: true,
        }
    }
}

/// `RPGraph::CalculateDesiredSize` for one axis: marks horizontal (or
/// vertical) leaves and accumulates each leaf's chain in both directions.
///
/// The dependency graph is a DAG after [`break_cycles`], and a node can be
/// shared by many chains: the plain recursive traversal re-walks the same
/// subgraph once per path and grows exponentially on layered constraints
/// (every child aligned with the previous two, for example). Instead each
/// node's traversal in each direction is summarized as a constant-size
/// transform over the running min/max (and its capping flags), computed once
/// per node and applied in constant time wherever the traversal reaches it.
/// A centered-with-panel node transforms min and max together and depends on
/// the absolute traversal position; such a node is marked opaque and falls
/// back to the literal traversal, whose children still use transforms. The
/// literal fallback memoizes each node's state transition per incoming
/// accumulator and position so shared chains through a centered node do not
/// repeat identical subproblems.
fn calculate_desired(constraints: &[AxisConstraints], desired: &[f32]) -> f32 {
    let count = constraints.len();
    let mut leaf = vec![true; count];
    for node in 0..count {
        unmark_neighbors_as_leaves(constraints, node, &mut leaf);
    }
    let mut memo = TransformMemo::new(count);
    let mut states = AccumulationMemo::new();
    let mut total = 0.0_f32;
    for (node, &is_leaf) in leaf.iter().enumerate() {
        if !is_leaf {
            continue;
        }
        let mut accumulator = Accumulator::default();
        accumulate_positive(
            constraints,
            desired,
            node,
            0.0,
            &mut accumulator,
            &mut memo,
            &mut states,
        );
        total = total.max(accumulator.max - accumulator.min);
    }
    let combined: f64 = desired
        .iter()
        .map(|&extent| non_negative(extent) as f64)
        .sum();
    // Repeatedly re-centering through a shared conflicting chain doubles the
    // running extent without bound. A non-repeating traversal can cover at
    // most twice the children's combined extent (symmetric around a center),
    // so anything larger is that numeric runaway: use the combined extent
    // instead of a huge (or overflowing) panel.
    if total.is_finite() && total as f64 <= combined * 2.0 {
        non_negative(total)
    } else {
        combined.min(f32::MAX as f64) as f32
    }
}

/// `RPNode::UnmarkNeighborsAsHorizontalOrVerticalLeaves` for one axis.
fn unmark_neighbors_as_leaves(constraints: &[AxisConstraints], node: usize, leaf: &mut [bool]) {
    let constraint = constraints[node];
    let mut centered_from_start = false;
    let mut centered_from_end = false;

    if !constraint.start_with_panel {
        if let Some(neighbor) = constraint.start_with {
            leaf[neighbor] = false;
        } else if constraint.center_with.is_some() {
            centered_from_start = true;
        } else if let Some(neighbor) = constraint.position_after {
            leaf[neighbor] = false;
        }
    }

    if !constraint.end_with_panel {
        if let Some(neighbor) = constraint.end_with {
            leaf[neighbor] = false;
        } else if constraint.center_with.is_some() {
            centered_from_end = true;
        } else if let Some(neighbor) = constraint.position_before {
            leaf[neighbor] = false;
        }
    }

    if centered_from_start
        && centered_from_end
        && let Some(neighbor) = constraint.center_with
    {
        leaf[neighbor] = false;
    }
}

/// The running min/max and capping flags of one
/// `RPGraph::AccumulatePositive/NegativeDesiredWidth/Height` traversal.
#[derive(Clone, Copy, Debug, Default)]
struct Accumulator {
    min: f32,
    max: f32,
    min_capped: bool,
    max_capped: bool,
}

/// A sequence of min/max events and panel caps on one side of an axis,
/// normalized to the traversal position the sequence starts at. It reproduces
/// `AccumulatePositive/NegativeDesiredWidth/Height` exactly without visiting
/// the underlying DAG again:
///
/// - entering with the cap flag set applies only `active_true` (events and
///   capped-event caps; silent caps do nothing);
/// - entering uncapped takes the first cap (if any) as the new value, then
///   applies `after_cap`; without a cap it applies `plain_events`.
#[derive(Clone, Copy, Debug)]
struct ExtremeTransform {
    has_cap: bool,
    first_cap: f32,
    after_cap: f32,
    active_true: f32,
    plain_events: f32,
}

impl ExtremeTransform {
    fn identity(is_max: bool) -> Self {
        let id = if is_max {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        };
        Self {
            has_cap: false,
            first_cap: id,
            after_cap: id,
            active_true: id,
            plain_events: id,
        }
    }

    fn join(is_max: bool, a: f32, b: f32) -> f32 {
        if is_max { a.max(b) } else { a.min(b) }
    }

    fn event(is_max: bool, value: f32) -> Self {
        let id = if is_max {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        };
        Self {
            has_cap: false,
            first_cap: id,
            after_cap: id,
            active_true: value,
            plain_events: value,
        }
    }

    /// A cap that only sets an uncapped value and does nothing once capped.
    fn silent_cap(is_max: bool, value: f32) -> Self {
        let id = if is_max {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        };
        Self {
            has_cap: true,
            first_cap: value,
            after_cap: id,
            active_true: id,
            plain_events: id,
        }
    }

    /// A cap that sets an uncapped value and otherwise acts as an event.
    fn capped_cap(is_max: bool, value: f32) -> Self {
        let id = if is_max {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        };
        Self {
            has_cap: true,
            first_cap: value,
            after_cap: id,
            active_true: value,
            plain_events: id,
        }
    }

    fn compose(self, next: Self, is_max: bool) -> Self {
        let id = if is_max {
            f32::NEG_INFINITY
        } else {
            f32::INFINITY
        };
        let plain_events = Self::join(is_max, self.plain_events, next.plain_events);
        let active_true = Self::join(is_max, self.active_true, next.active_true);
        if self.has_cap {
            Self {
                has_cap: true,
                first_cap: self.first_cap,
                after_cap: Self::join(is_max, self.after_cap, next.active_true),
                active_true,
                plain_events,
            }
        } else if next.has_cap {
            Self {
                has_cap: true,
                first_cap: next.first_cap,
                after_cap: next.after_cap,
                active_true,
                plain_events,
            }
        } else {
            Self {
                has_cap: false,
                first_cap: id,
                after_cap: id,
                active_true,
                plain_events,
            }
        }
    }

    fn shift(mut self, delta: f32) -> Self {
        self.first_cap += delta;
        self.after_cap += delta;
        self.active_true += delta;
        self.plain_events += delta;
        self
    }

    fn apply(self, is_max: bool, value: f32, capped: bool) -> (f32, bool) {
        let join = |a, b| Self::join(is_max, a, b);
        if capped {
            (join(value, self.active_true), true)
        } else if self.has_cap {
            (join(self.first_cap, self.after_cap), true)
        } else {
            (join(value, self.plain_events), false)
        }
    }
}

/// One direction's traversal summarized over both sides of the axis.
#[derive(Clone, Copy, Debug)]
struct AxisTransform {
    min: ExtremeTransform,
    max: ExtremeTransform,
}

impl AxisTransform {
    fn identity() -> Self {
        Self {
            min: ExtremeTransform::identity(false),
            max: ExtremeTransform::identity(true),
        }
    }

    fn event_min(value: f32) -> Self {
        Self {
            min: ExtremeTransform::event(false, value),
            ..Self::identity()
        }
    }

    fn event_max(value: f32) -> Self {
        Self {
            max: ExtremeTransform::event(true, value),
            ..Self::identity()
        }
    }

    fn silent_cap_min(value: f32) -> Self {
        Self {
            min: ExtremeTransform::silent_cap(false, value),
            ..Self::identity()
        }
    }

    fn silent_cap_max(value: f32) -> Self {
        Self {
            max: ExtremeTransform::silent_cap(true, value),
            ..Self::identity()
        }
    }

    fn capped_cap_min(value: f32) -> Self {
        Self {
            min: ExtremeTransform::capped_cap(false, value),
            ..Self::identity()
        }
    }

    fn capped_cap_max(value: f32) -> Self {
        Self {
            max: ExtremeTransform::capped_cap(true, value),
            ..Self::identity()
        }
    }

    fn compose(self, next: Self) -> Self {
        Self {
            min: self.min.compose(next.min, false),
            max: self.max.compose(next.max, true),
        }
    }

    fn shift(self, delta: f32) -> Self {
        Self {
            min: self.min.shift(delta),
            max: self.max.shift(delta),
        }
    }

    fn apply(self, accumulator: &mut Accumulator, position: f32) {
        let shifted = self.shift(position);
        let (min, min_capped) = shifted
            .min
            .apply(false, accumulator.min, accumulator.min_capped);
        accumulator.min = min;
        accumulator.min_capped = min_capped;
        let (max, max_capped) = shifted
            .max
            .apply(true, accumulator.max, accumulator.max_capped);
        accumulator.max = max;
        accumulator.max_capped = max_capped;
    }
}

/// Memoized traversal transforms for one axis; an opaque slot means the node
/// has a centered-with-panel transform in its reachable subgraph.
#[derive(Clone, Copy, Debug)]
enum TransformSlot {
    Unvisited,
    Visiting,
    Opaque,
    Exact(AxisTransform),
}

struct TransformMemo {
    positive: Vec<TransformSlot>,
    negative: Vec<TransformSlot>,
}

impl TransformMemo {
    fn new(count: usize) -> Self {
        Self {
            positive: vec![TransformSlot::Unvisited; count],
            negative: vec![TransformSlot::Unvisited; count],
        }
    }
}

/// True when both sides of the traversal treat the node as centered with a
/// sibling: `AccumulatePositive/Negative` then only adds an event and visits
/// that sibling, which stays representable as a transform.
fn centered_with_sibling(constraint: AxisConstraints) -> bool {
    !constraint.start_with_panel
        && constraint.start_with.is_none()
        && !constraint.end_with_panel
        && constraint.end_with.is_none()
        && constraint.center_with.is_some()
}

/// Transitively compose a child's transform, shifted to this node's position.
fn compose_child(
    transform: AxisTransform,
    constraints: &[AxisConstraints],
    desired: &[f32],
    neighbor: usize,
    positive: bool,
    delta: f32,
    memo: &mut TransformMemo,
) -> Option<AxisTransform> {
    let child = exact_transform(constraints, desired, neighbor, positive, memo)?;
    Some(transform.compose(child.shift(delta)))
}

/// The transform for `accumulate_positive(node)` (`positive`) or
/// `accumulate_negative(node)`, or `None` when the traversal cannot be
/// summarized because it contains a centered-with-panel transform.
fn exact_transform(
    constraints: &[AxisConstraints],
    desired: &[f32],
    node: usize,
    positive: bool,
    memo: &mut TransformMemo,
) -> Option<AxisTransform> {
    let current = if positive {
        memo.positive[node]
    } else {
        memo.negative[node]
    };
    match current {
        TransformSlot::Exact(transform) => return Some(transform),
        TransformSlot::Opaque | TransformSlot::Visiting => return None,
        TransformSlot::Unvisited => {}
    }
    if positive {
        memo.positive[node] = TransformSlot::Visiting;
    } else {
        memo.negative[node] = TransformSlot::Visiting;
    }
    let built = build_transform(constraints, desired, node, positive, memo);
    let slot = match built {
        Some(transform) => TransformSlot::Exact(transform),
        None => TransformSlot::Opaque,
    };
    if positive {
        memo.positive[node] = slot;
    } else {
        memo.negative[node] = slot;
    }
    built
}

fn build_transform(
    constraints: &[AxisConstraints],
    desired: &[f32],
    node: usize,
    positive: bool,
    memo: &mut TransformMemo,
) -> Option<AxisTransform> {
    let constraint = constraints[node];
    let extent = desired[node];
    let centered_both = centered_with_sibling(constraint);
    // The centered-with-panel branch couples min and max and resets min to
    // the absolute origin; fall back to the literal traversal for it.
    if !centered_both && constraint.is_center_anchored() {
        return None;
    }

    let mut transform = AxisTransform::identity();
    if positive {
        transform = transform.compose(AxisTransform::event_max(extent));
        if constraint.start_with_panel {
            transform = transform.compose(AxisTransform::silent_cap_max(extent));
        } else if let Some(neighbor) = constraint.start_with {
            // AlignLeftWith and AlignRightWith to the same node only visit
            // the latter (below).
            if constraint.start_with != constraint.end_with {
                transform = compose_child(
                    transform,
                    constraints,
                    desired,
                    neighbor,
                    false,
                    extent,
                    memo,
                )?;
            }
        } else if constraint.center_with.is_none()
            && let Some(neighbor) = constraint.position_after
        {
            transform = compose_child(
                transform,
                constraints,
                desired,
                neighbor,
                true,
                extent,
                memo,
            )?;
        }

        if constraint.end_with_panel {
            transform = transform.compose(AxisTransform::capped_cap_min(0.0));
        } else if let Some(neighbor) = constraint.end_with {
            transform = compose_child(transform, constraints, desired, neighbor, true, 0.0, memo)?;
        } else if constraint.center_with.is_none()
            && let Some(neighbor) = constraint.position_before
        {
            transform = compose_child(transform, constraints, desired, neighbor, false, 0.0, memo)?;
        }

        if centered_both {
            let neighbor = constraint.center_with.expect("centered with a sibling");
            let edge = extent / 2.0 - desired[neighbor] / 2.0;
            transform = transform.compose(AxisTransform::event_min(edge));
            transform = compose_child(transform, constraints, desired, neighbor, true, edge, memo)?;
        }
    } else {
        transform = transform.compose(AxisTransform::event_min(-extent));
        if constraint.end_with_panel {
            transform = transform.compose(AxisTransform::silent_cap_min(-extent));
        } else if let Some(neighbor) = constraint.end_with {
            // AlignRightWith and AlignLeftWith to the same node only visit
            // the latter (below).
            if constraint.end_with != constraint.start_with {
                transform = compose_child(
                    transform,
                    constraints,
                    desired,
                    neighbor,
                    true,
                    -extent,
                    memo,
                )?;
            }
        } else if constraint.center_with.is_none()
            && let Some(neighbor) = constraint.position_before
        {
            transform = compose_child(
                transform,
                constraints,
                desired,
                neighbor,
                false,
                -extent,
                memo,
            )?;
        }

        if constraint.start_with_panel {
            transform = transform.compose(AxisTransform::capped_cap_max(0.0));
        } else if let Some(neighbor) = constraint.start_with {
            transform = compose_child(transform, constraints, desired, neighbor, false, 0.0, memo)?;
        } else if constraint.center_with.is_none()
            && let Some(neighbor) = constraint.position_after
        {
            transform = compose_child(transform, constraints, desired, neighbor, true, 0.0, memo)?;
        }

        if centered_both {
            let neighbor = constraint.center_with.expect("centered with a sibling");
            let edge = desired[neighbor] / 2.0 - extent / 2.0;
            transform = transform.compose(AxisTransform::event_max(edge));
            transform =
                compose_child(transform, constraints, desired, neighbor, false, edge, memo)?;
        }
    }
    Some(transform)
}

/// Identifies one literal-fallback call by its node, direction, position and
/// incoming accumulator state, including the panel-cap flags.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct AccumulationKey {
    node: usize,
    positive: bool,
    position: u32,
    min: u32,
    max: u32,
    min_capped: bool,
    max_capped: bool,
}

impl AccumulationKey {
    fn new(node: usize, positive: bool, position: f32, accumulator: &Accumulator) -> Self {
        fn bits(value: f32) -> u32 {
            // Normalize -0.0 so m and -m share a cached transition.
            if value == 0.0 { 0 } else { value.to_bits() }
        }
        Self {
            node,
            positive,
            position: bits(position),
            min: bits(accumulator.min),
            max: bits(accumulator.max),
            min_capped: accumulator.min_capped,
            max_capped: accumulator.max_capped,
        }
    }
}

#[derive(Default)]
struct AccumulationMemo {
    entries: HashMap<AccumulationKey, Accumulator>,
}

impl AccumulationMemo {
    fn new() -> Self {
        Self::default()
    }
}

/// `RPGraph::AccumulatePositiveDesiredWidth` / `...Height`.
fn accumulate_positive(
    constraints: &[AxisConstraints],
    desired: &[f32],
    node: usize,
    position: f32,
    accumulator: &mut Accumulator,
    memo: &mut TransformMemo,
    states: &mut AccumulationMemo,
) {
    if let Some(transform) = exact_transform(constraints, desired, node, true, memo) {
        transform.apply(accumulator, position);
        return;
    }
    let key = AccumulationKey::new(node, true, position, accumulator);
    if let Some(output) = states.entries.get(&key).copied() {
        *accumulator = output;
        return;
    }
    let constraint = constraints[node];
    let initial = position;
    let mut centered_from_start = false;
    let mut centered_from_end = false;

    let position = position + desired[node];
    accumulator.max = accumulator.max.max(position);

    if constraint.start_with_panel {
        if !accumulator.max_capped {
            accumulator.max = position;
            accumulator.max_capped = true;
        }
    } else if let Some(neighbor) = constraint.start_with {
        // If the AlignLeftWith and AlignRightWith nodes are the same, skip
        // the former: the latter is visited below.
        if constraint.start_with != constraint.end_with {
            accumulate_negative(
                constraints,
                desired,
                neighbor,
                position,
                accumulator,
                memo,
                states,
            );
        }
    } else if constraint.center_with.is_some() {
        centered_from_start = true;
    } else if let Some(neighbor) = constraint.position_after {
        accumulate_positive(
            constraints,
            desired,
            neighbor,
            position,
            accumulator,
            memo,
            states,
        );
    }

    if constraint.end_with_panel {
        if accumulator.min_capped {
            accumulator.min = accumulator.min.min(initial);
        } else {
            accumulator.min = initial;
            accumulator.min_capped = true;
        }
    } else if let Some(neighbor) = constraint.end_with {
        accumulate_positive(
            constraints,
            desired,
            neighbor,
            initial,
            accumulator,
            memo,
            states,
        );
    } else if constraint.center_with.is_some() {
        centered_from_end = true;
    } else if let Some(neighbor) = constraint.position_before {
        accumulate_negative(
            constraints,
            desired,
            neighbor,
            initial,
            accumulator,
            memo,
            states,
        );
    }

    if centered_from_start && centered_from_end {
        let neighbor = constraint.center_with.expect("centered with a sibling");
        let center = position - desired[node] / 2.0;
        let edge = center - desired[neighbor] / 2.0;
        accumulator.min = accumulator.min.min(edge);
        accumulate_positive(
            constraints,
            desired,
            neighbor,
            edge,
            accumulator,
            memo,
            states,
        );
    } else if constraint.is_center_anchored() {
        let center = position - desired[node] / 2.0;
        let upper = accumulator.max - center;
        let lower = center - accumulator.min;
        accumulator.max = upper.max(lower) * 2.0;
        accumulator.min = 0.0;
    }
    states.entries.insert(key, *accumulator);
}

/// `RPGraph::AccumulateNegativeDesiredWidth` / `...Height`.
fn accumulate_negative(
    constraints: &[AxisConstraints],
    desired: &[f32],
    node: usize,
    position: f32,
    accumulator: &mut Accumulator,
    memo: &mut TransformMemo,
    states: &mut AccumulationMemo,
) {
    if let Some(transform) = exact_transform(constraints, desired, node, false, memo) {
        transform.apply(accumulator, position);
        return;
    }
    let key = AccumulationKey::new(node, false, position, accumulator);
    if let Some(output) = states.entries.get(&key).copied() {
        *accumulator = output;
        return;
    }
    let constraint = constraints[node];
    let initial = position;
    let mut centered_from_start = false;
    let mut centered_from_end = false;

    let position = position - desired[node];
    accumulator.min = accumulator.min.min(position);

    if constraint.end_with_panel {
        if !accumulator.min_capped {
            accumulator.min = position;
            accumulator.min_capped = true;
        }
    } else if let Some(neighbor) = constraint.end_with {
        // If the AlignRightWith and AlignLeftWith nodes are the same, skip
        // the former: the latter is visited below.
        if constraint.end_with != constraint.start_with {
            accumulate_positive(
                constraints,
                desired,
                neighbor,
                position,
                accumulator,
                memo,
                states,
            );
        }
    } else if constraint.center_with.is_some() {
        centered_from_end = true;
    } else if let Some(neighbor) = constraint.position_before {
        accumulate_negative(
            constraints,
            desired,
            neighbor,
            position,
            accumulator,
            memo,
            states,
        );
    }

    if constraint.start_with_panel {
        if accumulator.max_capped {
            accumulator.max = accumulator.max.max(initial);
        } else {
            accumulator.max = initial;
            accumulator.max_capped = true;
        }
    } else if let Some(neighbor) = constraint.start_with {
        accumulate_negative(
            constraints,
            desired,
            neighbor,
            initial,
            accumulator,
            memo,
            states,
        );
    } else if constraint.center_with.is_some() {
        centered_from_start = true;
    } else if let Some(neighbor) = constraint.position_after {
        accumulate_positive(
            constraints,
            desired,
            neighbor,
            initial,
            accumulator,
            memo,
            states,
        );
    }

    if centered_from_start && centered_from_end {
        let neighbor = constraint.center_with.expect("centered with a sibling");
        let center = position + desired[node] / 2.0;
        let edge = center + desired[neighbor] / 2.0;
        accumulator.max = accumulator.max.max(edge);
        accumulate_negative(
            constraints,
            desired,
            neighbor,
            edge,
            accumulator,
            memo,
            states,
        );
    } else if constraint.is_center_anchored() {
        let center = position + desired[node] / 2.0;
        let upper = accumulator.max - center;
        let lower = center - accumulator.min;
        accumulator.max = upper.max(lower) * 2.0;
        accumulator.min = 0.0;
    }
    states.entries.insert(key, *accumulator);
}

/// `RPGraph::CalculateMeasureRectHorizontally` / `...Vertically`.
fn calculate_measure_rect(constraint: AxisConstraints, arrange: &[Rect], available: f32) -> Rect {
    let mut origin = 0.0_f32;
    let mut size = available;
    let mut centered_from_start = false;
    let mut centered_from_end = false;

    if !constraint.start_with_panel {
        if let Some(neighbor) = constraint.start_with {
            origin = arrange[neighbor].origin;
            size -= origin;
        } else if constraint.center_with.is_some() {
            centered_from_start = true;
        } else if let Some(neighbor) = constraint.position_after {
            origin = arrange[neighbor].origin + arrange[neighbor].size;
            size -= origin;
        }
    }

    if !constraint.end_with_panel {
        if let Some(neighbor) = constraint.end_with {
            size -= available - (arrange[neighbor].origin + arrange[neighbor].size);
        } else if constraint.center_with.is_some() {
            centered_from_end = true;
        } else if let Some(neighbor) = constraint.position_before {
            size -= available - arrange[neighbor].origin;
        }
    }

    if centered_from_start
        && centered_from_end
        && let Some(neighbor) = constraint.center_with
    {
        let center = arrange[neighbor].origin + arrange[neighbor].size / 2.0;
        size = center.min(available - center) * 2.0;
        origin = center - size / 2.0;
    }

    Rect { origin, size }
}

/// `RPGraph::CalculateArrangeRectHorizontally` / `...Vertically`.
fn calculate_arrange_rect(constraint: AxisConstraints, measure: Rect, desired: f32) -> Rect {
    let desired_size = measure.size.min(desired);
    let mut origin = measure.origin;
    let mut size = desired_size;

    if constraint.is_start_anchored() {
        if constraint.is_end_anchored() {
            origin = measure.origin;
            size = measure.size;
        }
    } else if constraint.is_end_anchored() {
        origin = measure.origin + measure.size - desired_size;
    } else if constraint.is_center_anchored() {
        origin = measure.origin + measure.size / 2.0 - desired_size / 2.0;
    }

    Rect { origin, size }
}

struct SolveState {
    measure: Vec<Rect>,
    arrange: Vec<Rect>,
    measured: Vec<bool>,
    pending: Vec<bool>,
}

/// `RPGraph::MeasureNodes` and the pseudo-arrange done in the measure pass
/// (WinUI only recalculates on arrange when the final size differs from the
/// measured available size; here they are the same size).
fn solve_slots(constraints: &[AxisConstraints], desired: &[f32], available: f32) -> Vec<AxisSlot> {
    let count = constraints.len();
    if count == 0 {
        return Vec::new();
    }
    if !available.is_finite() {
        return vec![AxisSlot::unbounded(); count];
    }
    let available = non_negative(available);
    let mut state = SolveState {
        measure: vec![Rect::default(); count],
        arrange: vec![Rect::default(); count],
        measured: vec![false; count],
        pending: vec![false; count],
    };
    for node in 0..count {
        measure_node(constraints, desired, node, available, &mut state);
    }
    (0..count)
        .map(|node| {
            let constraint = constraints[node];
            let origin = sanitize_origin(state.arrange[node].origin);
            if constraint.is_stretched() {
                AxisSlot {
                    origin,
                    fixed_size: Some(non_negative(state.arrange[node].size)),
                    max_size: None,
                    unbounded: false,
                }
            } else {
                AxisSlot {
                    origin,
                    fixed_size: None,
                    max_size: Some(non_negative(state.measure[node].size)),
                    unbounded: false,
                }
            }
        })
        .collect()
}

/// `RPGraph::MeasureNode` without the child measure call: the child's
/// desired size is supplied, so the pass only computes the rects.
fn measure_node(
    constraints: &[AxisConstraints],
    desired: &[f32],
    node: usize,
    available: f32,
    state: &mut SolveState,
) {
    if state.measured[node] || state.pending[node] {
        return;
    }
    state.pending[node] = true;
    let constraint = constraints[node];
    let neighbors = [
        constraint.position_before,
        constraint.position_after,
        constraint.start_with,
        constraint.end_with,
        constraint.center_with,
    ];
    for neighbor in neighbors.into_iter().flatten() {
        measure_node(constraints, desired, neighbor, available, state);
    }
    state.pending[node] = false;

    let measure = calculate_measure_rect(constraint, &state.arrange, available);
    state.measure[node] = measure;
    state.measured[node] = true;
    state.arrange[node] = calculate_arrange_rect(constraint, measure, desired[node]);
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
            // Mount frames are relative to the direct superview. RelativePanel
            // wraps every child in an unlabelled clipping slot inside an
            // unlabelled content layer, so climb through unlabelled ancestors
            // to report the frame relative to the nearest labelled ancestor.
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

        fn parent_of(&self, label: &str) -> u32 {
            *self
                .parents
                .get(&self.id(label))
                .unwrap_or_else(|| panic!("missing parent for `{label}`"))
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
                        .map(|id| {
                            self.first_label_in_subtree(*id)
                                .unwrap_or_else(|| format!("{id:?}"))
                        })
                        .collect()
                })
                .unwrap_or_default()
        }

        /// The content layer holding the slots: the parent of a child's slot.
        fn content_layer(&self, label: &str) -> u32 {
            let slot = self.parent_of(label);
            *self
                .parents
                .get(&slot)
                .unwrap_or_else(|| panic!("missing content layer for `{label}`"))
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

    #[allow(clippy::too_many_arguments)]
    fn horizontal(
        start_with_panel: bool,
        end_with_panel: bool,
        center_with_panel: bool,
        start_with: Option<usize>,
        end_with: Option<usize>,
        center_with: Option<usize>,
        position_after: Option<usize>,
        position_before: Option<usize>,
    ) -> AxisConstraints {
        AxisConstraints {
            start_with_panel,
            end_with_panel,
            center_with_panel,
            start_with,
            end_with,
            center_with,
            position_after,
            position_before,
        }
    }

    /// The WinUI Gallery sample's graph solved directly: Red, Blue
    /// (`RightOf` Red, margin 8), Green (`AlignRightWithPanel`) and Yellow
    /// (`AlignHorizontalCenterWith` Green, `Below` Green, margin 8) in a
    /// 300 DIP wide panel.
    fn gallery_constraints() -> (Vec<AxisConstraints>, Vec<AxisConstraints>) {
        let horizontal = vec![
            horizontal(false, false, false, None, None, None, None, None),
            horizontal(false, false, false, None, None, None, Some(0), None),
            horizontal(false, true, false, None, None, None, None, None),
            horizontal(false, false, false, None, None, Some(2), None, None),
        ];
        let vertical = vec![
            AxisConstraints::default(),
            AxisConstraints::default(),
            AxisConstraints::default(),
            AxisConstraints {
                position_after: Some(2),
                ..Default::default()
            },
        ];
        (horizontal, vertical)
    }

    #[test]
    fn solver_gallery_slots_match_winui_measure_and_arrange() {
        let (horizontal, vertical) = gallery_constraints();
        let widths = [50.0_f32, 58.0, 50.0, 50.0];
        let heights = [50.0_f32, 50.0, 50.0, 58.0];

        assert_eq!(calculate_desired(&horizontal, &widths), 108.0);
        assert_eq!(calculate_desired(&vertical, &heights), 108.0);

        let h_slots = solve_slots(&horizontal, &widths, 300.0);
        assert_eq!(
            h_slots,
            vec![
                AxisSlot {
                    origin: 0.0,
                    fixed_size: None,
                    max_size: Some(300.0),
                    unbounded: false,
                },
                AxisSlot {
                    origin: 50.0,
                    fixed_size: None,
                    max_size: Some(250.0),
                    unbounded: false,
                },
                AxisSlot {
                    origin: 250.0,
                    fixed_size: None,
                    max_size: Some(300.0),
                    unbounded: false,
                },
                AxisSlot {
                    origin: 250.0,
                    fixed_size: None,
                    max_size: Some(50.0),
                    unbounded: false,
                },
            ]
        );
        let v_slots = solve_slots(&vertical, &heights, 108.0);
        assert_eq!(
            v_slots,
            vec![
                AxisSlot {
                    origin: 0.0,
                    fixed_size: None,
                    max_size: Some(108.0),
                    unbounded: false,
                },
                AxisSlot {
                    origin: 0.0,
                    fixed_size: None,
                    max_size: Some(108.0),
                    unbounded: false,
                },
                AxisSlot {
                    origin: 0.0,
                    fixed_size: None,
                    max_size: Some(108.0),
                    unbounded: false,
                },
                AxisSlot {
                    origin: 50.0,
                    fixed_size: None,
                    max_size: Some(58.0),
                    unbounded: false,
                },
            ]
        );

        // An infinite axis skips the rects and measures every slot at its
        // natural size.
        assert_eq!(
            solve_slots(&horizontal, &widths, f32::INFINITY),
            vec![AxisSlot::unbounded(); 4]
        );
    }

    #[test]
    fn solver_anchors_center_and_stretch() {
        // Default: at the start with the desired size.
        let plain = [AxisConstraints::default()];
        let slots = solve_slots(&plain, &[50.0], 300.0);
        assert_eq!(slots[0].origin, 0.0);
        assert_eq!(slots[0].fixed_size, None);
        assert_eq!(slots[0].max_size, Some(300.0));

        // Start + end anchors stretch across the available span.
        let stretched = [horizontal(true, true, false, None, None, None, None, None)];
        let slots = solve_slots(&stretched, &[50.0], 300.0);
        assert_eq!(slots[0].origin, 0.0);
        assert_eq!(slots[0].fixed_size, Some(300.0));
        assert_eq!(slots[0].max_size, None);

        // End anchor only: right-aligned at the desired size.
        let end = [horizontal(false, true, false, None, None, None, None, None)];
        let slots = solve_slots(&end, &[50.0], 300.0);
        assert_eq!(slots[0].origin, 250.0);
        assert_eq!(slots[0].fixed_size, None);

        // Centered in the panel: origin is the centered left edge and the
        // auto slot is bounded by the full span.
        let centered = [horizontal(false, false, true, None, None, None, None, None)];
        let slots = solve_slots(&centered, &[50.0], 300.0);
        assert_eq!(slots[0].origin, 125.0);
        assert_eq!(slots[0].fixed_size, None);
        assert_eq!(slots[0].max_size, Some(300.0));

        // Centered with a sibling whose rect starts at 40 and is 60 wide.
        let centered_with = vec![
            horizontal(false, false, false, None, None, None, Some(0), None),
            horizontal(false, false, false, None, None, Some(0), None, None),
        ];
        let slots = solve_slots(&centered_with, &[40.0, 20.0], 300.0);
        // Neighbor's arrange rect is (0, 40) with desired 40; its center is
        // 20; the centered child's measure rect is (0, 40) wide with center
        // 20, and its arrange rect is centered in that: 10..30.
        assert_eq!(slots[1].origin, 10.0);
        assert_eq!(slots[1].max_size, Some(40.0));
    }

    fn gallery_panel() -> impl Styled + Accessible {
        let block = |label: &'static str, color: AdaptiveColor| {
            view().label(label).w(px(50.0)).h(px(50.0)).bg(color)
        };
        fluent_relative_panel(RelativePanelSettings::new(), move |panel| {
            panel
                .child("red", block("red", AdaptiveColor::rgb(0xFF0000, 0xFF0000)))
                .child(
                    "blue",
                    block("blue", AdaptiveColor::rgb(0x0000FF, 0x0000FF)).ml(px(8.0)),
                )
                .right_of("red")
                .child(
                    "green",
                    block("green", AdaptiveColor::rgb(0x008000, 0x008000)),
                )
                .align_right_with_panel(true)
                .child(
                    "yellow",
                    block("yellow", AdaptiveColor::rgb(0xFFFF00, 0xFFFF00)).mt(px(8.0)),
                )
                .align_horizontal_center_with("green")
                .below("green")
        })
    }

    #[component]
    fn GallerySpecimen() -> impl IntoElement {
        view()
            .flex_row()
            .items_start()
            .child(gallery_panel().label("gallery").w(px(300.0)))
    }

    #[test]
    fn gallery_sample_matches_winui_gallery() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GallerySpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "gallery", (0.0, 0.0, 300.0, 108.0));
        assert_frame(&tree, "red", (0.0, 0.0, 50.0, 50.0));
        // Blue's slot starts at Red's right edge (50) and is as wide as its
        // 8 DIP left margin plus its 50 DIP width; the margin shifts the
        // visual frame to 58.
        assert_frame(&tree, "blue", (58.0, 0.0, 50.0, 50.0));
        assert_frame(&tree, "green", (250.0, 0.0, 50.0, 50.0));
        // Yellow is centered over Green (slot 250..300) and below it (slot
        // top 50); its top margin shifts the visual frame to 58.
        assert_frame(&tree, "yellow", (250.0, 58.0, 50.0, 50.0));
        assert!(
            tree.style("gallery").overflow_hidden,
            "the panel clips its children like WinUI's layout clip"
        );
        assert!(
            !tree.animated,
            "RelativePanel has no template, visual states or animation of its own"
        );
    }

    #[component]
    fn AnchorsSpecimen() -> impl IntoElement {
        let block = |label: &'static str, width: f32, height: f32| {
            view().label(label).w(px(width)).h(px(height))
        };
        view().flex_row().items_start().child(
            fluent_relative_panel(RelativePanelSettings::new(), |panel| {
                panel
                    .child("a", block("a", 40.0, 30.0))
                    .child("b", block("b", 60.0, 20.0))
                    .below("a")
                    .child("c", block("c", 30.0, 10.0))
                    .above("b")
                    .child("d", block("d", 20.0, 10.0))
                    .right_of("a")
                    .child("e", block("e", 15.0, 10.0))
                    .left_of("d")
                    .child("f", view().label("f").h(px(10.0)))
                    .align_left_with("b")
                    .align_right_with("b")
                    .align_top_with("b")
                    .child("g", block("g", 20.0, 10.0))
                    .align_horizontal_center_with("b")
                    .child("h", block("h", 30.0, 10.0))
                    .align_horizontal_center_with_panel(true)
                    .child("i", block("i", 10.0, 20.0))
                    .align_vertical_center_with_panel(true)
                    .child("j", view().label("j").h(px(10.0)))
                    .right_of("a")
                    .align_right_with_panel(true)
                    .child("k", view().label("k").w(px(10.0)))
                    .align_right_with_panel(true)
                    .align_top_with_panel(true)
                    .align_bottom_with_panel(true)
            })
            .label("anchors")
            .w(px(200.0))
            .h(px(120.0)),
        )
    }

    #[test]
    fn anchors_align_and_stretch_match_winui() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AnchorsSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "anchors", (0.0, 0.0, 200.0, 120.0));
        assert_frame(&tree, "a", (0.0, 0.0, 40.0, 30.0));
        // Below a, at its top-left corner.
        assert_frame(&tree, "b", (0.0, 30.0, 60.0, 20.0));
        // Above b: bottom edge meets b's top edge at 30.
        assert_frame(&tree, "c", (0.0, 20.0, 30.0, 10.0));
        // RightOf a: left edge meets a's right edge at 40.
        assert_frame(&tree, "d", (40.0, 0.0, 20.0, 10.0));
        // LeftOf d: right edge meets d's left edge at 40.
        assert_frame(&tree, "e", (25.0, 0.0, 15.0, 10.0));
        // AlignLeftWith + AlignRightWith b stretches f to b's 60 DIP width;
        // its natural width is 0 and the single-cell grid stretches it.
        assert_frame(&tree, "f", (0.0, 30.0, 60.0, 10.0));
        // Center-aligned with b (center 30).
        assert_frame(&tree, "g", (20.0, 0.0, 20.0, 10.0));
        // Centered horizontally in the 200 DIP panel.
        assert_frame(&tree, "h", (85.0, 0.0, 30.0, 10.0));
        // Centered vertically in the 120 DIP panel.
        assert_frame(&tree, "i", (0.0, 50.0, 10.0, 20.0));
        // RightOf a and AlignRightWithPanel stretches j from 40 to 200.
        assert_frame(&tree, "j", (40.0, 0.0, 160.0, 10.0));
        // AlignTopWithPanel + AlignBottomWithPanel stretches k to the full
        // 120 DIP height even though its label has no explicit height.
        assert_frame(&tree, "k", (190.0, 0.0, 10.0, 120.0));
        assert!(!tree.animated);
    }

    #[component]
    fn AutoSizeSpecimen() -> impl IntoElement {
        view().flex_row().items_start().child(
            fluent_relative_panel(
                RelativePanelSettings::new()
                    .padding(Edges::all(4.0_f32))
                    .border_thickness(Edges::all(2.0_f32)),
                |panel| {
                    panel
                        .child("a", view().label("a").w(px(50.0)).h(px(50.0)))
                        .child("b", view().label("b").w(px(60.0)).h(px(20.0)))
                        .right_of("a")
                        .child("c", view().label("c").w(px(30.0)).h(px(10.0)))
                        .below("a")
                },
            )
            .label("auto-panel"),
        )
    }

    #[test]
    fn auto_size_follows_the_solved_desired_size_plus_padding_and_border() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AutoSizeSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Desired content: 50 + 60 wide, 50 + 10 high; padding 4 and border
        // 2 on each side add 12.
        assert_frame(&tree, "auto-panel", (0.0, 0.0, 122.0, 72.0));
        assert_frame(&tree, "a", (6.0, 6.0, 50.0, 50.0));
        assert_frame(&tree, "b", (56.0, 6.0, 60.0, 20.0));
        assert_frame(&tree, "c", (6.0, 56.0, 30.0, 10.0));
        assert!(!tree.animated);
    }

    #[component]
    fn AutoSizeDoubleEdgeSpecimen() -> impl IntoElement {
        view().flex_row().items_start().child(
            fluent_relative_panel(RelativePanelSettings::new(), |panel| {
                panel
                    .child("a", view().label("a").w(px(200.0)).h(px(20.0)))
                    .child("b", view().label("b").h(px(20.0)))
                    .below("a")
                    .align_left_with("a")
                    .align_right_with("a")
            })
            .label("auto-double-edge"),
        )
    }

    #[test]
    fn auto_sized_panel_keeps_double_edge_stretch_width() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AutoSizeDoubleEdgeSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "auto-double-edge", (0.0, 0.0, 200.0, 40.0));
        assert_frame(&tree, "a", (0.0, 0.0, 200.0, 20.0));
        // b has no width of its own: AlignLeftWith + AlignRightWith a stretch
        // it to a's 200 DIP width even though the panel width is auto.
        assert_frame(&tree, "b", (0.0, 20.0, 200.0, 20.0));
        assert!(!tree.animated);
    }

    #[component]
    fn StyledSpecimen() -> impl IntoElement {
        view().flex_row().items_start().child(
            fluent_relative_panel(
                RelativePanelSettings::new()
                    .padding(Edges {
                        top: 4.0,
                        right: 8.0,
                        bottom: 4.0,
                        left: 8.0,
                    })
                    .border_brush(AdaptiveColor::rgb(0x112233, 0x445566))
                    .border_thickness(Edges::all(2.0_f32))
                    .corner_radius(Corners {
                        top_left: 1.0,
                        top_right: 2.0,
                        bottom_right: 3.0,
                        bottom_left: 4.0,
                    })
                    .background(AdaptiveColor::rgb(0xFFFFFF, 0x000000)),
                |panel| panel.child("a", view().label("a").w(px(40.0)).h(px(30.0))),
            )
            .label("styled")
            .w(px(200.0)),
        )
    }

    #[test]
    fn appearance_props_paint_and_inset_children_and_follow_appearance() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<StyledSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Height: 30 content + 8 padding + 4 border. Child inset by border 2
        // + padding left 8 = 10.
        assert_frame(&tree, "styled", (0.0, 0.0, 200.0, 42.0));
        assert_frame(&tree, "a", (10.0, 6.0, 40.0, 30.0));

        let style = tree.style("styled");
        assert_eq!(style.background, Color::rgba(255, 255, 255, 255));
        assert_eq!(style.borders.widths, Edges::all(Points(2.0)));
        assert_eq!(
            style.borders.colors,
            [Color::rgba(0x11, 0x22, 0x33, 255); 4]
        );
        assert_eq!(
            style.corner_radius,
            Corners {
                top_left: Some(Points(1.0)),
                top_right: Some(Points(2.0)),
                bottom_right: Some(Points(3.0)),
                bottom_left: Some(Points(4.0)),
            }
        );
        assert!(style.overflow_hidden);
        assert!(!tree.animated);

        core.set_appearance(Appearance::Dark);
        flush(&mut core, &mut tree);
        let dark = tree.style("styled");
        assert_eq!(dark.background, Color::rgba(0, 0, 0, 255));
        assert_eq!(dark.borders.colors, [Color::rgba(0x44, 0x55, 0x66, 255); 4]);
        assert!(!tree.animated);
    }

    #[component]
    fn WrappingTextSpecimen() -> impl IntoElement {
        view().flex_row().items_start().child(
            fluent_relative_panel(RelativePanelSettings::new(), |panel| {
                panel
                    .child("blocker", view().label("blocker").w(px(70.0)).h(px(10.0)))
                    .child(
                        "text",
                        fluent_text_block(
                            "A long wrapping sentence in a RelativePanel should wrap in the space left by its blocker",
                            TextBlockSettings::new().wrapping(TextWrapping::Wrap),
                        ),
                    )
                    .right_of("blocker")
            })
            .label("wrap-panel")
            .w(px(120.0)),
        )
    }

    #[test]
    fn wrapping_text_is_constrained_by_the_measure_rect_and_grows_the_panel() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<WrappingTextSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "blocker", (0.0, 0.0, 70.0, 10.0));
        let panel = xywh(&tree.frame("wrap-panel"));
        let text_id = *tree.text_nodes.last().expect("text node");
        let text = xywh(&tree.frame_of(text_id));
        assert_eq!(panel.0, 0.0);
        assert_eq!(panel.2, 120.0);
        // RightOf the 70 DIP blocker leaves 50 DIP, so the text wraps there
        // instead of taking its natural single-line width.
        assert!(text.2 <= 50.0 + 0.05, "text width should fit 50: {text:?}");
        assert!(
            text.3 > 30.0,
            "wrapped text should be several lines: {text:?}"
        );
        assert!(
            (panel.3 - text.3).abs() <= 0.05,
            "auto height follows the wrapped text: panel {panel:?}, text {text:?}"
        );
        assert!(!tree.animated);
    }

    #[component]
    fn ReactiveSpecimen() -> impl IntoElement {
        let right_of = signal(false);
        let z_index = signal(0_i32);
        let right_of_prop: Prop<Option<SharedString>> =
            computed(move || right_of.get().then(|| SharedString::from("a"))).into();
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_relative_panel(RelativePanelSettings::new(), move |panel| {
                    panel
                        .child_with(
                            "b",
                            RelativeConstraints::new()
                                .right_of(right_of_prop)
                                .z_index(z_index),
                            view().label("b").w(px(30.0)).h(px(20.0)),
                        )
                        .child("a", view().label("a").w(px(40.0)).h(px(30.0)))
                })
                .label("reactive")
                .w(px(200.0))
                .h(px(100.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Move")
                    .on_press(move || {
                        right_of.set(true);
                        z_index.set(2);
                    }),
            )
    }

    #[test]
    fn reactive_constraints_and_z_index_update_without_animation() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ReactiveSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "a", (0.0, 0.0, 40.0, 30.0));
        assert_frame(&tree, "b", (0.0, 0.0, 30.0, 20.0));
        let layer = tree.content_layer("a");
        let labels = |tree: &Tree| -> Vec<String> {
            tree.order(layer)
                .into_iter()
                .filter(|label| label == "a" || label == "b")
                .collect()
        };
        assert_eq!(labels(&tree), ["b", "a"]);
        assert!(!tree.animated);

        let move_button = tree.id("Move");
        assert!(core.component_event(move_button, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "a", (0.0, 0.0, 40.0, 30.0));
        assert_frame(&tree, "b", (40.0, 0.0, 30.0, 20.0));
        assert_eq!(
            labels(&tree),
            ["a", "b"],
            "raising z_index moves the slot above its sibling"
        );
        assert!(
            !tree.animated,
            "reactive constraints and z_index changes must not animate"
        );
    }

    #[component]
    fn UnknownAndCyclicSpecimen() -> impl IntoElement {
        view().flex_row().items_start().child(
            fluent_relative_panel(RelativePanelSettings::new(), |panel| {
                panel
                    .child("a", view().label("a").w(px(40.0)).h(px(30.0)))
                    .right_of("missing")
                    .left_of("a")
                    .above("")
                    .child("b", view().label("b").w(px(20.0)).h(px(20.0)))
                    .right_of("c")
                    .child("c", view().label("c").w(px(20.0)).h(px(20.0)))
                    .right_of("b")
            })
            .label("cyclic")
            .w(px(200.0))
            .h(px(100.0)),
        )
    }

    #[test]
    fn unknown_self_and_cyclic_constraints_are_ignored_without_failing_layout() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<UnknownAndCyclicSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // a's unknown, empty and self constraints do nothing.
        assert_frame(&tree, "cyclic", (0.0, 0.0, 200.0, 100.0));
        assert_frame(&tree, "a", (0.0, 0.0, 40.0, 30.0));
        // b RightOf c and c RightOf b: the edge that closes the cycle (c's)
        // is dropped in WinUI's dependency order, so c stays at 0 and b
        // follows it at 20.
        assert_frame(&tree, "c", (0.0, 0.0, 20.0, 20.0));
        assert_frame(&tree, "b", (20.0, 0.0, 20.0, 20.0));
        assert!(!tree.animated);
    }

    #[component]
    fn NestedSpecimen() -> impl IntoElement {
        view().flex_row().items_start().child(
            fluent_relative_panel(RelativePanelSettings::new(), |panel| {
                panel
                    .child(
                        "inner",
                        fluent_relative_panel(RelativePanelSettings::new(), |inner| {
                            inner
                                .child("p", view().label("p").w(px(20.0)).h(px(10.0)))
                                .child("q", view().label("q").w(px(30.0)).h(px(10.0)))
                                .right_of("p")
                                .child("r", view().label("r").w(px(20.0)).h(px(20.0)))
                                .below("p")
                        })
                        .label("inner")
                        .w(px(80.0))
                        .h(px(60.0)),
                    )
                    .align_right_with_panel(true)
                    .align_bottom_with_panel(true)
            })
            .label("outer")
            .w(px(200.0))
            .h(px(100.0)),
        )
    }

    #[test]
    fn nested_relative_panels_lay_out_independently() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<NestedSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "outer", (0.0, 0.0, 200.0, 100.0));
        assert_frame(&tree, "inner", (120.0, 40.0, 80.0, 60.0));
        assert_frame(&tree, "p", (0.0, 0.0, 20.0, 10.0));
        assert_frame(&tree, "q", (20.0, 0.0, 30.0, 10.0));
        assert_frame(&tree, "r", (0.0, 10.0, 20.0, 20.0));
        assert!(!tree.animated);
    }

    #[test]
    fn settings_and_constraints_defaults_and_setters_follow_winui() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();

        let settings = RelativePanelSettings::new();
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

        let built = RelativePanelSettings::new()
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

        let defaults = RelativeConstraints::new();
        assert_eq!(defaults.left_of.get_untracked(), None);
        assert_eq!(defaults.above.get_untracked(), None);
        assert_eq!(defaults.right_of.get_untracked(), None);
        assert_eq!(defaults.below.get_untracked(), None);
        assert_eq!(defaults.align_left_with.get_untracked(), None);
        assert_eq!(defaults.align_top_with.get_untracked(), None);
        assert_eq!(defaults.align_right_with.get_untracked(), None);
        assert_eq!(defaults.align_bottom_with.get_untracked(), None);
        assert_eq!(defaults.align_horizontal_center_with.get_untracked(), None);
        assert_eq!(defaults.align_vertical_center_with.get_untracked(), None);
        assert!(!defaults.align_left_with_panel.get_untracked());
        assert!(!defaults.align_top_with_panel.get_untracked());
        assert!(!defaults.align_right_with_panel.get_untracked());
        assert!(!defaults.align_bottom_with_panel.get_untracked());
        assert!(!defaults.align_horizontal_center_with_panel.get_untracked());
        assert!(!defaults.align_vertical_center_with_panel.get_untracked());
        assert_eq!(defaults.z_index.get_untracked(), 0);

        let constraints = RelativeConstraints::new()
            .left_of("l")
            .above("a")
            .right_of("r")
            .below("b")
            .align_left_with("al")
            .align_top_with("at")
            .align_right_with("ar")
            .align_bottom_with("ab")
            .align_horizontal_center_with("ah")
            .align_vertical_center_with("av")
            .align_left_with_panel(true)
            .align_top_with_panel(true)
            .align_right_with_panel(true)
            .align_bottom_with_panel(true)
            .align_horizontal_center_with_panel(true)
            .align_vertical_center_with_panel(true)
            .z_index(7_i32);
        assert_eq!(
            constraints.left_of.get_untracked(),
            Some(SharedString::from("l"))
        );
        assert_eq!(
            constraints.above.get_untracked(),
            Some(SharedString::from("a"))
        );
        assert_eq!(
            constraints.right_of.get_untracked(),
            Some(SharedString::from("r"))
        );
        assert_eq!(
            constraints.below.get_untracked(),
            Some(SharedString::from("b"))
        );
        assert_eq!(
            constraints.align_left_with.get_untracked(),
            Some(SharedString::from("al"))
        );
        assert_eq!(
            constraints.align_top_with.get_untracked(),
            Some(SharedString::from("at"))
        );
        assert_eq!(
            constraints.align_right_with.get_untracked(),
            Some(SharedString::from("ar"))
        );
        assert_eq!(
            constraints.align_bottom_with.get_untracked(),
            Some(SharedString::from("ab"))
        );
        assert_eq!(
            constraints.align_horizontal_center_with.get_untracked(),
            Some(SharedString::from("ah"))
        );
        assert_eq!(
            constraints.align_vertical_center_with.get_untracked(),
            Some(SharedString::from("av"))
        );
        assert!(constraints.align_left_with_panel.get_untracked());
        assert!(constraints.align_top_with_panel.get_untracked());
        assert!(constraints.align_right_with_panel.get_untracked());
        assert!(constraints.align_bottom_with_panel.get_untracked());
        assert!(
            constraints
                .align_horizontal_center_with_panel
                .get_untracked()
        );
        assert!(constraints.align_vertical_center_with_panel.get_untracked());
        assert_eq!(constraints.z_index.get_untracked(), 7);

        assert_eq!(non_negative(12.5), 12.5);
        assert_eq!(non_negative(-1.0), 0.0);
        assert_eq!(non_negative(f32::NAN), 0.0);
        assert_eq!(non_negative(f32::INFINITY), 0.0);
        assert_eq!(sanitize_origin(-3.0), -3.0);
        assert_eq!(sanitize_origin(f32::NAN), 0.0);
        assert_eq!(sanitize_origin(f32::NEG_INFINITY), 0.0);

        assert_eq!(clamp_z_index(0), 0);
        assert_eq!(clamp_z_index(-7), -7);
        assert_eq!(clamp_z_index(Z_INDEX_LIMIT), Z_INDEX_LIMIT);
        assert_eq!(clamp_z_index(-Z_INDEX_LIMIT), -Z_INDEX_LIMIT);
        assert_eq!(clamp_z_index(i32::MAX), Z_INDEX_LIMIT);
        assert_eq!(clamp_z_index(i32::MIN), -Z_INDEX_LIMIT);
    }

    #[component]
    fn RtlSpecimen() -> impl IntoElement {
        view()
            .direction(LayoutDirection::Rtl)
            .child(gallery_panel().label("gallery-rtl").w(px(300.0)))
    }

    #[test]
    fn right_to_left_keeps_physical_left_and_top() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<RtlSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "gallery-rtl", (0.0, 0.0, 300.0, 108.0));
        assert_frame(&tree, "red", (0.0, 0.0, 50.0, 50.0));
        assert_frame(&tree, "blue", (58.0, 0.0, 50.0, 50.0));
        assert_frame(&tree, "green", (250.0, 0.0, 50.0, 50.0));
        assert_frame(&tree, "yellow", (250.0, 58.0, 50.0, 50.0));
        assert!(!tree.animated);
    }

    #[test]
    fn centered_shared_chain_stays_within_combined_extent() {
        let widths = [
            20.0_f32, 59.0, 63.0, 15.0, 43.0, 75.0, 72.0, 61.0, 48.0, 71.0,
        ];
        for n in 6..=widths.len() {
            let mut constraints = vec![AxisConstraints::default(); n];
            constraints[0].center_with_panel = true;
            for (i, constraint) in constraints.iter_mut().enumerate().skip(2) {
                constraint.start_with = Some(i - 1);
                constraint.end_with = Some(i - 2);
            }
            let desired = &widths[..n];
            let combined: f32 = desired.iter().sum();
            let result = calculate_desired(&constraints, desired);
            assert!(result.is_finite() && result > 0.0, "n={n} result={result}");
            assert!(
                result <= combined * 2.0,
                "n={n} result={result} exceeds twice combined {combined}"
            );
        }
    }

    #[component]
    fn VariedCenterChainSpecimen() -> impl IntoElement {
        const LABELS: [&str; 16] = [
            "v0", "v1", "v2", "v3", "v4", "v5", "v6", "v7", "v8", "v9", "v10", "v11", "v12", "v13",
            "v14", "v15",
        ];
        view().flex_row().items_start().child(
            fluent_relative_panel(RelativePanelSettings::new(), |panel| {
                let mut panel = panel
                    .child(LABELS[0], view().label(LABELS[0]).w(px(20.0)).h(px(10.0)))
                    .align_horizontal_center_with_panel(true);
                panel = panel.child(LABELS[1], view().label(LABELS[1]).w(px(21.0)).h(px(10.0)));
                for index in 2..LABELS.len() {
                    panel = panel
                        .child(
                            LABELS[index],
                            view()
                                .label(LABELS[index])
                                .w(px(20.0 + index as f32))
                                .h(px(10.0)),
                        )
                        .align_left_with(LABELS[index - 1])
                        .align_right_with(LABELS[index - 2]);
                }
                panel
            })
            .label("varied-center-chain"),
        )
    }

    #[test]
    fn varied_width_centered_shared_chain_keeps_a_finite_panel() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<VariedCenterChainSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        let panel = tree.frame("varied-center-chain");
        assert!(panel.size.width.0.is_finite() && panel.size.width.0 > 0.0);
        assert_eq!(panel.size.height.0, 10.0);
        for index in 0..16 {
            let label = format!("v{index}");
            let frame = tree.frame(&label);
            let left = frame.origin.x.0;
            let right = left + frame.size.width.0;
            assert!(
                left.is_finite() && right.is_finite(),
                "{label} frame is finite"
            );
            assert!(
                left >= 0.0 && right <= panel.size.width.0,
                "{label} stays visible"
            );
        }
        assert!(!tree.animated);
    }

    #[test]
    fn transform_summary_matches_literal_accumulation() {
        for n in 2..=10 {
            let mut constraints = vec![AxisConstraints::default(); n];
            for (i, constraint) in constraints.iter_mut().enumerate().skip(2) {
                constraint.start_with = Some(i - 1);
                constraint.end_with = Some(i - 2);
            }
            let desired = vec![10.0_f32; n];
            assert_eq!(
                calculate_desired(&constraints, &desired),
                10.0,
                "shared chain of {n} nodes"
            );
        }

        let chain_rev = {
            let n = 6;
            let mut constraints = vec![AxisConstraints::default(); n];
            for (i, constraint) in constraints.iter_mut().enumerate().take(n - 2) {
                constraint.start_with = Some(i + 1);
                constraint.end_with = Some(i + 2);
            }
            calculate_desired(&constraints, &vec![10.0_f32; n])
        };
        assert_eq!(chain_rev, 10.0);

        // Centered-with-panel and its centered sibling use the literal
        // traversal; the surrounding transform summary must not change them.
        let with_center = {
            let constraints = vec![
                AxisConstraints {
                    center_with_panel: true,
                    ..Default::default()
                },
                AxisConstraints {
                    start_with: Some(0),
                    end_with: Some(0),
                    ..Default::default()
                },
            ];
            calculate_desired(&constraints, &[40.0, 20.0])
        };
        assert_eq!(with_center, 40.0);

        let with_positions = {
            let constraints = vec![
                AxisConstraints {
                    center_with_panel: true,
                    ..Default::default()
                },
                AxisConstraints {
                    position_after: Some(0),
                    ..Default::default()
                },
            ];
            calculate_desired(&constraints, &[40.0, 20.0])
        };
        assert_eq!(with_positions, 80.0);
    }

    #[test]
    fn shared_dependency_chain_solves_without_exponential_retraversal() {
        let n = 36;
        let mut constraints = vec![AxisConstraints::default(); n];
        for (i, constraint) in constraints.iter_mut().enumerate().skip(2) {
            constraint.start_with = Some(i - 1);
            constraint.end_with = Some(i - 2);
        }
        let desired = vec![10.0_f32; n];
        let started = std::time::Instant::now();
        let result = calculate_desired(&constraints, &desired);
        let elapsed = started.elapsed();
        assert_eq!(result, 10.0);
        // The literal traversal re-walks shared subgraphs and takes over a
        // second for this chain in a Debug build; the memoized transform
        // summary stays well below a frame.
        assert!(
            elapsed < std::time::Duration::from_millis(250),
            "shared dependency chain took {elapsed:?}"
        );
    }

    #[test]
    fn panel_centered_shared_dependency_chain_solves_in_linear_time() {
        let n = 36;
        let mut constraints = vec![AxisConstraints::default(); n];
        constraints[0].center_with_panel = true;
        for (i, constraint) in constraints.iter_mut().enumerate().skip(2) {
            constraint.start_with = Some(i - 1);
            constraint.end_with = Some(i - 2);
        }
        let desired = vec![10.0_f32; n];
        let started = std::time::Instant::now();
        let result = calculate_desired(&constraints, &desired);
        let elapsed = started.elapsed();
        assert_eq!(result, 10.0);
        // Centered nodes use the literal traversal; its state memoization must
        // keep the shared chain linear instead of re-walking every path.
        assert!(
            elapsed < std::time::Duration::from_millis(250),
            "centered shared dependency chain took {elapsed:?}"
        );
    }
}
