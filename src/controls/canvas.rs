//! WinUI's `Canvas`: absolute positioning of children from the top-left
//! corner through `Canvas.Left`, `Canvas.Top` and `Canvas.ZIndex`.
//!
//! `Canvas` is a `Panel`, not a `Control`: plain WinUI `Canvas` has no
//! template, visual states, focus handling or animation of its own. Its
//! layout measures every child with unbounded space, reports a 0 × 0 desired
//! size, arranges each child at its `Left`/`Top` offset at the child's own
//! desired size, and does not clip children to its bounds. `ZIndex` orders
//! drawing and hit testing; equal values keep declaration order and negative
//! values are allowed. This module builds the same panel over NSH.

use nsh_core::element::{AnyElement, Element, Styled};
use nsh_core::prelude::*;

/// The maximum magnitude WinUI documents for `Canvas.ZIndex`.
const Z_INDEX_LIMIT: i32 = 1_000_000;

/// Optional appearance of a [`fluent_canvas`].
///
/// `Canvas` has only one own visual property in WinUI, `Panel.Background`,
/// which is `null` (fully transparent) by default. Geometry such as `Width`,
/// `Height`, alignment and opacity is the returned element's own style and
/// stays settable with [`Styled`].
#[derive(Clone, Copy, Debug, Default)]
pub struct CanvasSettings {
    /// `Background`: the fill painted behind the children.
    ///
    /// Reactive, and takes an [`AdaptiveColor`] so a theme colour follows
    /// light, dark and high-contrast modes. `None` paints nothing, like the
    /// null default.
    pub background: Option<Prop<AdaptiveColor>>,
}

impl CanvasSettings {
    /// The default settings: no background.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the `Background` fill.
    pub fn background(mut self, color: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.background = Some(color.into());
        self
    }
}

/// The child list of a [`fluent_canvas`], built with attached properties.
///
/// Each child is placed at its own `Canvas.Left`/`Canvas.Top` offset from the
/// canvas's top-left corner and at its own desired size. `ZIndex` orders
/// overlapping children; the default `0` keeps declaration order.
#[derive(Default)]
pub struct CanvasBuilder {
    children: Vec<AnyElement>,
}

impl CanvasBuilder {
    /// An empty canvas child list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a child at `(0, 0)` with `ZIndex` 0.
    pub fn child<E>(self, child: E) -> Self
    where
        E: Element + Styled,
    {
        self.child_at(0.0_f32, 0.0_f32, child)
    }

    /// Adds a child at `Left` and `Top` (DIPs) with `ZIndex` 0.
    ///
    /// Both coordinates are reactive and may be negative; non-finite values
    /// fall back to `0`.
    pub fn child_at<E>(
        self,
        left: impl Into<Prop<f32>>,
        top: impl Into<Prop<f32>>,
        child: E,
    ) -> Self
    where
        E: Element + Styled,
    {
        self.child_with_z(left, top, 0_i32, child)
    }

    /// Adds a child at `Left` and `Top` (DIPs) with `ZIndex`.
    ///
    /// `ZIndex` is reactive. Higher values draw and hit-test above lower
    /// values; equal values keep declaration order; negative values go
    /// behind the default 0. Values are clamped to WinUI's documented
    /// `±1,000,000` range.
    pub fn child_with_z<E>(
        mut self,
        left: impl Into<Prop<f32>>,
        top: impl Into<Prop<f32>>,
        z_index: impl Into<Prop<i32>>,
        child: E,
    ) -> Self
    where
        E: Element + Styled,
    {
        let left = left.into();
        let top = top.into();
        let z_index = z_index.into();
        let placed = child
            .relative()
            .left(move || px(coordinate(left.get())))
            .top(move || px(coordinate(top.get())))
            .z_index(move || clamp_z_index(z_index.get()))
            .col_start(1_i16)
            .row_start(1_i16)
            .self_start();
        self.children.push(placed.into_element());
        self
    }
}

/// WinUI's `Canvas`: a panel that places children at absolute coordinates.
///
/// `children` adds them in declaration order through a [`CanvasBuilder`].
/// `Canvas` reports a `0 × 0` desired size regardless of its children and
/// does not clip them; give it an explicit size or let its parent stretch it.
/// It has no focus, keyboard handling, template or animation of its own:
/// interactive children keep their own behaviour, hit testing and
/// accessibility.
///
/// ```ignore
/// use fluent_nsh::controls::{CanvasSettings, fluent_canvas};
///
/// let panel = fluent_nsh::controls::fluent_canvas(
///     CanvasSettings::new(),
///     |canvas| {
///         canvas
///             .child_at(20.0, 20.0, first)
///             .child_with_z(60.0, 20.0, 2, second)
///     },
/// )
/// .size(px(140.0));
/// ```
pub fn fluent_canvas(
    settings: CanvasSettings,
    children: impl FnOnce(CanvasBuilder) -> CanvasBuilder,
) -> impl Element + Styled {
    let CanvasSettings { background } = settings;
    let children = children(CanvasBuilder::new());
    let mut canvas = view().relative().flex_none();
    if let Some(background) = background {
        canvas = canvas.bg(move || background.get());
    }
    // Children sit in one grid cell whose tracks are `max-content`, and their
    // `left`/`top` are relative offsets: that measures every child with
    // unbounded space, keeps its desired size instead of stretching it to the
    // Canvas, and leaves the Canvas itself with a 0 × 0 desired size. (An
    // absolutely positioned child measured directly by NSH would shrink to
    // fit the Canvas' available space and wrap text.)
    let layer = view()
        .absolute()
        .left(px(0.0))
        .top(px(0.0))
        .grid()
        .grid_template_columns("max-content")
        .grid_template_rows("max-content")
        .items_start()
        .app_class(Some("justify-items-start".into()))
        .children(children.children);
    canvas.child(layer)
}

/// Finite `Left`/`Top` coordinates, in DIPs; invalid values rest at `0`.
fn coordinate(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// `ZIndex` restricted to WinUI's documented range.
fn clamp_z_index(value: i32) -> i32 {
    value.clamp(-Z_INDEX_LIMIT, Z_INDEX_LIMIT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::{TextBlockSettings, TextWrapping, fluent_text_block};
    use nsh_core::{
        ApproxTextEngine, Bounds, Color, Core, EventKind, EventPayload, MountItem, Points, Size,
        element::{LayoutDirection, Root},
        platform::Appearance,
    };
    use std::collections::HashMap;

    const EPSILON: f32 = 0.01;

    #[derive(Clone, Copy, Debug)]
    struct StyleSample {
        background: Color,
        opacity: f32,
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
                                opacity: style.opacity,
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

        fn frame(&self, label: &str) -> Bounds<Points> {
            self.frame_of(self.id(label))
        }

        fn style_of(&self, id: u32) -> StyleSample {
            self.styles.get(&id).copied().unwrap_or(StyleSample {
                background: Color::rgba(0, 0, 0, 0),
                opacity: 1.0,
                overflow_hidden: false,
            })
        }

        /// The Canvas root of a direct child's node: child -> grid layer -> Canvas.
        fn canvas_root(&self, child_label: &str) -> u32 {
            let child = self.id(child_label);
            let layer = *self
                .parents
                .get(&child)
                .unwrap_or_else(|| panic!("`{child_label}` has no parent"));
            *self
                .parents
                .get(&layer)
                .unwrap_or_else(|| panic!("layer of `{child_label}` has no parent"))
        }

        fn layer_of(&self, child_label: &str) -> u32 {
            let child = self.id(child_label);
            *self
                .parents
                .get(&child)
                .unwrap_or_else(|| panic!("`{child_label}` has no parent"))
        }

        fn order(&self, parent: u32) -> Vec<String> {
            self.children
                .get(&parent)
                .map(|ids| {
                    ids.iter()
                        .map(|id| {
                            self.labels
                                .get(id)
                                .cloned()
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

    fn assert_frame(tree: &Tree, label: &str, expected: (f32, f32, f32, f32)) {
        let actual = xywh(&tree.frame(label));
        assert_eq!(
            actual.0, expected.0,
            "`{label}` x: {actual:?} vs {expected:?}"
        );
        assert_eq!(
            actual.1, expected.1,
            "`{label}` y: {actual:?} vs {expected:?}"
        );
        assert_eq!(
            actual.2, expected.2,
            "`{label}` width: {actual:?} vs {expected:?}"
        );
        assert_eq!(
            actual.3, expected.3,
            "`{label}` height: {actual:?} vs {expected:?}"
        );
    }

    fn assert_rect(tree: &Tree, id: u32, expected: (f32, f32, f32, f32), what: &str) {
        let actual = xywh(&tree.frame_of(id));
        assert!(
            (actual.0 - expected.0).abs() < EPSILON
                && (actual.1 - expected.1).abs() < EPSILON
                && (actual.2 - expected.2).abs() < EPSILON
                && (actual.3 - expected.3).abs() < EPSILON,
            "{what}: {actual:?} vs {expected:?}"
        );
    }

    fn test_core() -> Core<ApproxTextEngine> {
        Core::new(
            ApproxTextEngine,
            Size {
                width: Points(420.0),
                height: Points(420.0),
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
    fn settings_and_clamping_follow_winui() {
        let settings = CanvasSettings::new();
        assert!(settings.background.is_none());

        assert_eq!(coordinate(12.5), 12.5);
        assert_eq!(coordinate(-3.0), -3.0);
        assert_eq!(coordinate(f32::NAN), 0.0);
        assert_eq!(coordinate(f32::INFINITY), 0.0);
        assert_eq!(coordinate(f32::NEG_INFINITY), 0.0);

        assert_eq!(clamp_z_index(0), 0);
        assert_eq!(clamp_z_index(-7), -7);
        assert_eq!(clamp_z_index(Z_INDEX_LIMIT), Z_INDEX_LIMIT);
        assert_eq!(clamp_z_index(-Z_INDEX_LIMIT), -Z_INDEX_LIMIT);
        assert_eq!(clamp_z_index(i32::MAX), Z_INDEX_LIMIT);
        assert_eq!(clamp_z_index(i32::MIN), -Z_INDEX_LIMIT);
    }

    #[component]
    fn LayoutSpecimen() -> impl IntoElement {
        view().w(px(360.0)).h(px(360.0)).child(
            fluent_canvas(CanvasSettings::new(), |canvas| {
                canvas
                    .child(view().label("origin").w(px(40.0)).h(px(40.0)))
                    .child_at(
                        60.0_f32,
                        20.0_f32,
                        view().label("placed").w(px(40.0)).h(px(40.0)),
                    )
                    .child_at(
                        -10.0_f32,
                        -15.0_f32,
                        view().label("negative").w(px(30.0)).h(px(25.0)),
                    )
                    .child_at(
                        20.0_f32,
                        30.0_f32,
                        fluent_canvas(CanvasSettings::new(), |inner| {
                            inner.child_at(
                                5.0_f32,
                                7.0_f32,
                                view().label("nested").w(px(30.0)).h(px(30.0)),
                            )
                        })
                        .w(px(80.0))
                        .h(px(80.0)),
                    )
                    // A wrapping text block must be measured with unbounded
                    // space: in a 140 DIP Canvas it stays one natural line.
                    .child_at(
                        0.0_f32,
                        0.0_f32,
                        fluent_text_block(
                            "A long wrapping sentence that should not be constrained by the canvas width",
                            TextBlockSettings::new().wrapping(TextWrapping::Wrap),
                        ),
                    )
                    .child_at(
                        f32::NAN,
                        f32::INFINITY,
                        view().label("nonfinite").w(px(12.0)).h(px(12.0)),
                    )
                    // The Canvas must not overwrite a child's own classes/styles.
                    .child_at(
                        0.0_f32,
                        0.0_f32,
                        view()
                            .label("app-class")
                            .app_class(Some("opacity-50".into()))
                            .w(px(10.0))
                            .h(px(10.0)),
                    )
            })
            .w(px(140.0))
            .h(px(140.0)),
        )
    }

    #[test]
    fn places_children_at_left_top_and_measures_them_unconstrained() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<LayoutSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "origin", (0.0, 0.0, 40.0, 40.0));
        assert_frame(&tree, "placed", (60.0, 20.0, 40.0, 40.0));
        assert_frame(&tree, "negative", (-10.0, -15.0, 30.0, 25.0));
        assert_frame(&tree, "nonfinite", (0.0, 0.0, 12.0, 12.0));

        // Canvas 0 × 0 desired size becomes explicit 140 × 140 here, and a
        // nested Canvas positions its own children in its local coordinates.
        let canvas = tree.canvas_root("origin");
        assert_rect(&tree, canvas, (0.0, 0.0, 140.0, 140.0), "Canvas frame");
        let nested = tree.id("nested");
        let inner_layer = tree.parents[&nested];
        let inner_canvas = tree.parents[&inner_layer];
        assert_rect(
            &tree,
            inner_canvas,
            (20.0, 30.0, 80.0, 80.0),
            "nested Canvas frame",
        );
        assert_frame(&tree, "nested", (5.0, 7.0, 30.0, 30.0));

        let text = *tree.text_nodes.last().expect("text node");
        let (_, _, width, height) = xywh(&tree.frame_of(text));
        assert!(
            width > 300.0,
            "wrapping text must measure at its natural width, got {width}"
        );
        assert!(
            height < 40.0,
            "wrapping text must stay on one line, got height {height}"
        );

        let app_class = tree.id("app-class");
        assert!(
            (tree.style_of(app_class).opacity - 0.5).abs() < EPSILON,
            "Canvas overwrote the child's app class: opacity {}",
            tree.style_of(app_class).opacity
        );
        assert!(!tree.animated, "Canvas must not emit animation mount items");
    }

    #[component]
    fn ZeroAndOverflowSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .w(px(400.0))
            .h(px(400.0))
            .child(
                view()
                    .flex_row()
                    .items_start()
                    .w(px(300.0))
                    .h(px(50.0))
                    .child(fluent_canvas(CanvasSettings::new(), |canvas| {
                        canvas.child_at(
                            5.0_f32,
                            5.0_f32,
                            view().label("zero-child").w(px(10.0)).h(px(10.0)),
                        )
                    })),
            )
            .child(
                fluent_canvas(CanvasSettings::new(), |canvas| {
                    canvas
                        .child_at(
                            10.0_f32,
                            10.0_f32,
                            view().label("wide").w(px(240.0)).h(px(40.0)),
                        )
                        .child_at(
                            120.0_f32,
                            120.0_f32,
                            view().label("corner").w(px(40.0)).h(px(40.0)),
                        )
                })
                .w(px(140.0))
                .h(px(140.0)),
            )
    }

    #[test]
    fn reports_zero_desired_size_and_never_clips_children() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ZeroAndOverflowSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        let zero_canvas = tree.canvas_root("zero-child");
        assert_rect(
            &tree,
            zero_canvas,
            (0.0, 0.0, 0.0, 0.0),
            "auto-sized Canvas",
        );
        assert_frame(&tree, "zero-child", (5.0, 5.0, 10.0, 10.0));

        let canvas = tree.canvas_root("wide");
        // The first flex row takes 50 DIPs, so the sized Canvas starts below it.
        assert_rect(&tree, canvas, (0.0, 50.0, 140.0, 140.0), "sized Canvas");
        assert_frame(&tree, "wide", (10.0, 10.0, 240.0, 40.0));
        assert_frame(&tree, "corner", (120.0, 120.0, 40.0, 40.0));
        assert!(
            !tree.style_of(canvas).overflow_hidden,
            "Canvas must not clip children"
        );
        let layer = tree.parents[&tree.id("wide")];
        assert!(
            !tree.style_of(layer).overflow_hidden,
            "the internal layer must not clip children"
        );

        // NSH reports the area descendants cover outside the view so native
        // platforms can still hit-test children beyond the Canvas bounds.
        let extent = tree
            .overflow
            .get(&canvas)
            .copied()
            .flatten()
            .expect("Canvas overflow extent");
        let right = extent.origin.x.0 + extent.size.width.0;
        let bottom = extent.origin.y.0 + extent.size.height.0;
        assert!(
            right >= 160.0 && bottom >= 160.0,
            "overflow extent must cover out-of-bounds children: {extent:?}"
        );
    }

    #[component]
    fn ZOrderSpecimen() -> impl IntoElement {
        view().w(px(240.0)).h(px(240.0)).child(
            fluent_canvas(CanvasSettings::new(), |canvas| {
                canvas
                    .child_with_z(
                        0.0_f32,
                        0.0_f32,
                        -2_i32,
                        view().label("low").w(px(40.0)).h(px(40.0)),
                    )
                    .child_at(
                        10.0_f32,
                        10.0_f32,
                        view().label("first").w(px(40.0)).h(px(40.0)),
                    )
                    .child_at(
                        10.0_f32,
                        10.0_f32,
                        view().label("second").w(px(40.0)).h(px(40.0)),
                    )
                    .child_with_z(
                        10.0_f32,
                        10.0_f32,
                        5_i32,
                        view().label("top").w(px(60.0)).h(px(30.0)),
                    )
                    .child_with_z(
                        0.0_f32,
                        0.0_f32,
                        5_i32,
                        view().label("top-later").w(px(20.0)).h(px(20.0)),
                    )
            })
            .w(px(140.0))
            .h(px(140.0)),
        )
    }

    #[test]
    fn z_index_orders_children_and_equal_values_keep_declaration_order() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ZOrderSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        let layer = tree.layer_of("low");
        assert_eq!(
            tree.order(layer),
            ["low", "first", "second", "top", "top-later"],
            "native stacking order, bottom to top"
        );

        // Differently sized children keep their own desired sizes instead of
        // stretching to the widest or tallest sibling in the shared cell.
        assert_frame(&tree, "low", (0.0, 0.0, 40.0, 40.0));
        assert_frame(&tree, "first", (10.0, 10.0, 40.0, 40.0));
        assert_frame(&tree, "second", (10.0, 10.0, 40.0, 40.0));
        assert_frame(&tree, "top", (10.0, 10.0, 60.0, 30.0));
        assert_frame(&tree, "top-later", (0.0, 0.0, 20.0, 20.0));

        let canvas = tree.canvas_root("low");
        let style = tree.style_of(canvas);
        assert_eq!(
            style.background.to_f64().3,
            0.0,
            "no background must stay transparent"
        );
        assert!(!style.overflow_hidden);
        assert!(!tree.animated);
    }

    #[component]
    fn ReactiveSpecimen() -> impl IntoElement {
        let left = signal(10.0_f32);
        let top = signal(20.0_f32);
        let z_index = signal(0_i32);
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
            .w(px(300.0))
            .h(px(300.0))
            .child(
                fluent_canvas(CanvasSettings::new().background(background), |canvas| {
                    canvas
                        .child_with_z(
                            left,
                            top,
                            z_index,
                            view().label("moving").w(px(30.0)).h(px(20.0)),
                        )
                        .child_with_z(
                            0.0_f32,
                            0.0_f32,
                            1_i32,
                            view().label("fixed").w(px(30.0)).h(px(20.0)),
                        )
                })
                .w(px(140.0))
                .h(px(140.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Change")
                    .on_press(move || {
                        left.set(80.0);
                        top.set(90.0);
                        z_index.set(2);
                        warm.set(false);
                    }),
            )
    }

    #[test]
    fn reactive_offsets_z_index_and_background_update_without_animation() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ReactiveSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        let canvas = tree.canvas_root("moving");
        let layer = tree.layer_of("moving");
        assert_frame(&tree, "moving", (10.0, 20.0, 30.0, 20.0));
        assert_eq!(tree.order(layer), ["moving", "fixed"]);
        assert_eq!(
            tree.style_of(canvas).background,
            Color::rgba(255, 0, 0, 255),
            "light appearance background"
        );
        assert!(!tree.animated);

        let change = tree.id("Change");
        assert!(core.component_event(change, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "moving", (80.0, 90.0, 30.0, 20.0));
        assert_eq!(
            tree.order(layer),
            ["fixed", "moving"],
            "raising ZIndex moves the child above its sibling"
        );
        assert_eq!(
            tree.style_of(canvas).background,
            Color::rgba(0, 0, 255, 255),
            "reactive background"
        );

        core.set_appearance(Appearance::Dark);
        flush(&mut core, &mut tree);
        assert_eq!(
            tree.style_of(canvas).background,
            Color::rgba(255, 255, 0, 255),
            "adaptive background follows dark appearance"
        );
        assert_frame(&tree, "moving", (80.0, 90.0, 30.0, 20.0));
        assert!(
            !tree.animated,
            "reactive layout, ZIndex and appearance changes must not animate"
        );
    }

    #[component]
    fn RtlSpecimen() -> impl IntoElement {
        view()
            .direction(LayoutDirection::Rtl)
            .w(px(300.0))
            .h(px(300.0))
            .child(
                fluent_canvas(CanvasSettings::new(), |canvas| {
                    canvas.child_at(
                        10.0_f32,
                        20.0_f32,
                        view().label("rtl-child").w(px(40.0)).h(px(40.0)),
                    )
                })
                .w(px(140.0))
                .h(px(140.0)),
            )
    }

    #[test]
    fn left_and_top_stay_physical_in_rtl_layout() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<RtlSpecimen>(|| ()));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "rtl-child", (10.0, 20.0, 40.0, 40.0));
    }
}
