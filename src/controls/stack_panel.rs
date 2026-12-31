//! WinUI's `StackPanel`: lays children out in a single vertical or horizontal
//! line, with optional `Spacing`, `Padding`, border and background.
//!
//! `StackPanel` is a `Panel`, not a `Control`: plain WinUI `StackPanel` has no
//! template, visual states, focus handling or animation of its own. It
//! measures every child against the available cross-axis size and unbounded
//! main-axis space, then arranges them in declaration order separated by
//! `Spacing`. This module builds the same panel over NSH flex layout.
//!
//! ```ignore
//! use fluent_nsh::controls::{StackPanelSettings, fluent_stack_panel};
//!
//! let panel = fluent_stack_panel(
//!     StackPanelSettings::new().spacing(8.0_f32).padding_all(12.0_f32),
//!     |stack| stack.child(first).child(second).child(third),
//! );
//! ```

use nsh_core::element::Style;
use nsh_core::element::{AnyElement, Element, Styled};
use nsh_core::prelude::*;
use nsh_core::{PropertyValue, StyleKey, StyleValue};

/// Stacking direction of a [`fluent_stack_panel`], matching WinUI's
/// `Orientation`. The default is [`Vertical`](Self::Vertical).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StackPanelOrientation {
    /// Children top to bottom (`Orientation.Vertical`).
    #[default]
    Vertical,
    /// Children start to end (`Orientation.Horizontal`); right to left in
    /// right-to-left layout.
    Horizontal,
}

/// Appearance and layout settings of a [`fluent_stack_panel`].
///
/// Orientation, spacing, padding, borders, corners and background are
/// reactive and follow signals, memos and appearance changes.
#[derive(Clone, Debug)]
pub struct StackPanelSettings {
    /// `Orientation` (default [`StackPanelOrientation::Vertical`]). Reactive.
    pub orientation: Prop<StackPanelOrientation>,
    /// `Spacing` in DIPs (default `0`), added between adjacent visible
    /// children along the stacking axis. Negative values pull children
    /// together and overlap them, like WinUI. Reactive.
    pub spacing: Prop<f32>,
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

impl Default for StackPanelSettings {
    fn default() -> Self {
        Self {
            orientation: Prop::from(StackPanelOrientation::Vertical),
            spacing: Prop::from(0.0_f32),
            padding: Prop::from(Edges::all(0.0_f32)),
            border_brush: None,
            border_thickness: Prop::from(Edges::all(0.0_f32)),
            corner_radius: Prop::from(Corners::all(0.0_f32)),
            background: None,
        }
    }
}

impl StackPanelSettings {
    /// The default settings: vertical, no spacing, padding, border, corner
    /// radius or background.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `Orientation`. Reactive.
    pub fn orientation(mut self, orientation: impl Into<Prop<StackPanelOrientation>>) -> Self {
        self.orientation = orientation.into();
        self
    }

    /// Sets `Orientation` to `Horizontal`.
    pub fn horizontal(self) -> Self {
        self.orientation(StackPanelOrientation::Horizontal)
    }

    /// Sets `Orientation` to `Vertical`.
    pub fn vertical(self) -> Self {
        self.orientation(StackPanelOrientation::Vertical)
    }

    /// Sets `Spacing` in DIPs. Reactive.
    pub fn spacing(mut self, spacing: impl Into<Prop<f32>>) -> Self {
        self.spacing = spacing.into();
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

/// The child list of a [`fluent_stack_panel`].
///
/// Children are laid out in declaration order. Each child keeps its desired
/// size along the stacking axis and never grows or shrinks; on the cross axis
/// it stretches to the panel's inner size unless it sets its own size or
/// alignment. A child hidden with NSH's `.hidden()` (`display: none`) takes
/// no space and no gap, matching WinUI's `Visibility.Collapsed`.
#[derive(Default)]
pub struct StackPanelBuilder {
    children: Vec<AnyElement>,
}

impl StackPanelBuilder {
    /// An empty child list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a child after the previously added children.
    pub fn child<E>(mut self, child: E) -> Self
    where
        E: Element + Styled,
    {
        // WinUI arranges every child at its desired size along the stacking
        // axis; CSS flex items would otherwise shrink when the panel is
        // constrained, so each child opts out of growing and shrinking.
        self.children.push(child.flex_none().into_element());
        self
    }
}

/// WinUI's `StackPanel`: a panel that stacks children vertically or
/// horizontally.
///
/// `children` adds them in declaration order through a [`StackPanelBuilder`].
/// `StackPanel` has no focus, keyboard handling, template or animation of its
/// own: interactive children keep their own behaviour, hit testing and
/// accessibility.
///
/// Vertical stacks measure children against the panel's inner width and
/// unbounded height, then arrange them top to bottom with `Spacing` between
/// visible children. Horizontal stacks measure against unbounded width and
/// the inner height, then arrange them start to end (right to left in RTL).
/// Children never shrink to fit a constrained panel; overflowing content is
/// clipped to the panel's bounds, matching WinUI's layout clip.
pub fn fluent_stack_panel(
    settings: StackPanelSettings,
    children: impl FnOnce(StackPanelBuilder) -> StackPanelBuilder,
) -> impl Styled + Accessible {
    let StackPanelSettings {
        orientation,
        spacing,
        padding,
        border_brush,
        border_thickness,
        corner_radius,
        background,
    } = settings;
    let builder = children(StackPanelBuilder::new());

    let mut stack = view()
        .flex()
        .justify_start()
        .items_stretch()
        // WinUI layout-clips a StackPanel to its layout slot when its content
        // exceeds the arranged bounds; NSH flex containers paint overflow by
        // default, so clip to the panel bounds explicitly.
        .overflow_hidden()
        // The flex direction follows `Orientation` reactively: NSH has no
        // reactive `flex_row` / `flex_col` helper, so it is an inline style
        // applied after the element's own styles.
        .state_inline_style(move || flex_direction_style(orientation.get()))
        .gap(move || px(spacing_value(spacing.get())))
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
        stack = stack.border_color(move || brush.get());
    } else {
        // WinUI paints nothing for a null BorderBrush; NSH's default border
        // colour is opaque, so reserve border widths with a clear brush.
        stack = stack.border_color(AdaptiveColor::TRANSPARENT);
    }
    if let Some(background) = background {
        stack = stack.bg(move || background.get());
    }
    stack.children(builder.children)
}

/// Inline style that sets `flexDirection` from a [`StackPanelOrientation`].
fn flex_direction_style(orientation: StackPanelOrientation) -> Style {
    let direction = match orientation {
        StackPanelOrientation::Vertical => "column",
        StackPanelOrientation::Horizontal => "row",
    };
    let value = StyleKey::FlexDirection
        .parse_value(StyleValue::Str(direction))
        .unwrap_or(PropertyValue::Default);
    Style::default().with(StyleKey::FlexDirection, value)
}

/// Finite `Spacing` lengths, in DIPs; invalid values rest at `0`. Negative
/// finite values are kept because WinUI allows overlapping children.
fn spacing_value(value: f32) -> f32 {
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
            self.frame_of(self.id(label))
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
    fn settings_defaults_and_spacing_sanitization_follow_winui() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let settings = StackPanelSettings::new();
        assert_eq!(
            settings.orientation.get_untracked(),
            StackPanelOrientation::Vertical
        );
        assert_eq!(settings.spacing.get_untracked(), 0.0);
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

        assert_eq!(
            StackPanelOrientation::default(),
            StackPanelOrientation::Vertical
        );
        assert_eq!(
            flex_direction_style(StackPanelOrientation::Vertical),
            Style::default().with(
                StyleKey::FlexDirection,
                StyleKey::FlexDirection
                    .parse_value(StyleValue::Str("column"))
                    .unwrap()
            )
        );
        assert_eq!(
            flex_direction_style(StackPanelOrientation::Horizontal),
            Style::default().with(
                StyleKey::FlexDirection,
                StyleKey::FlexDirection
                    .parse_value(StyleValue::Str("row"))
                    .unwrap()
            )
        );

        assert_eq!(spacing_value(12.5), 12.5);
        assert_eq!(spacing_value(-10.0), -10.0);
        assert_eq!(spacing_value(f32::NAN), 0.0);
        assert_eq!(spacing_value(f32::INFINITY), 0.0);
        assert_eq!(spacing_value(f32::NEG_INFINITY), 0.0);

        assert_eq!(non_negative(12.5), 12.5);
        assert_eq!(non_negative(-1.0), 0.0);
        assert_eq!(non_negative(f32::NAN), 0.0);
        assert_eq!(non_negative(f32::INFINITY), 0.0);

        let built = StackPanelSettings::new()
            .horizontal()
            .spacing(-4.0_f32)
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
        assert_eq!(
            built.orientation.get_untracked(),
            StackPanelOrientation::Horizontal
        );
        assert_eq!(built.spacing.get_untracked(), -4.0);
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
        assert_eq!(
            built.clone().vertical().orientation.get_untracked(),
            StackPanelOrientation::Vertical
        );
    }

    fn block(label: &'static str, color: AdaptiveColor) -> impl Element + Styled {
        view()
            .label(label)
            .w(px(40.0))
            .h(px(40.0))
            .bg(color)
            .self_center()
    }

    #[component]
    fn GallerySpecimen() -> impl IntoElement {
        fluent_stack_panel(StackPanelSettings::new().spacing(8.0_f32), |stack| {
            stack
                .child(block("red", AdaptiveColor::rgb(0xFF0000, 0xFF0000)))
                .child(block("blue", AdaptiveColor::rgb(0x0000FF, 0x0000FF)))
                .child(block("green", AdaptiveColor::rgb(0x008000, 0x008000)))
                .child(block("yellow", AdaptiveColor::rgb(0xFFFF00, 0xFFFF00)))
        })
        .label("gallery")
        .w(px(200.0))
        .h(px(200.0))
    }

    #[test]
    fn gallery_vertical_stack_places_40_dip_blocks_with_spacing() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GallerySpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "gallery", (0.0, 0.0, 200.0, 200.0));
        // 40 DIP blocks centered on the cross axis, 8 DIP apart vertically.
        assert_frame(&tree, "red", (80.0, 0.0, 40.0, 40.0));
        assert_frame(&tree, "blue", (80.0, 48.0, 40.0, 40.0));
        assert_frame(&tree, "green", (80.0, 96.0, 40.0, 40.0));
        assert_frame(&tree, "yellow", (80.0, 144.0, 40.0, 40.0));
        assert_eq!(
            tree.order(tree.id("gallery")),
            ["red", "blue", "green", "yellow"]
        );
        assert!(tree.style("gallery").overflow_hidden);
        assert!(!tree.animated);
    }

    #[component]
    fn OrientationSwitchSpecimen() -> impl IntoElement {
        let orientation = signal(StackPanelOrientation::Vertical);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_stack_panel(
                    StackPanelSettings::new()
                        .orientation(orientation)
                        .spacing(8.0_f32),
                    |stack| {
                        stack
                            .child(block("red", AdaptiveColor::rgb(0xFF0000, 0xFF0000)))
                            .child(block("blue", AdaptiveColor::rgb(0x0000FF, 0x0000FF)))
                            .child(block("green", AdaptiveColor::rgb(0x008000, 0x008000)))
                            .child(block("yellow", AdaptiveColor::rgb(0xFFFF00, 0xFFFF00)))
                    },
                )
                .label("orientation")
                .w(px(200.0))
                .h(px(200.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Switch orientation")
                    .on_press(move || {
                        orientation.set(match orientation.get_untracked() {
                            StackPanelOrientation::Vertical => StackPanelOrientation::Horizontal,
                            StackPanelOrientation::Horizontal => StackPanelOrientation::Vertical,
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

        assert_frame(&tree, "red", (80.0, 0.0, 40.0, 40.0));
        assert_frame(&tree, "yellow", (80.0, 144.0, 40.0, 40.0));
        assert!(!tree.animated);

        let switch = tree.id("Switch orientation");
        assert!(core.component_event(switch, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);

        // Horizontal: 40 DIP blocks centered vertically, 8 DIP apart.
        assert_frame(&tree, "red", (0.0, 80.0, 40.0, 40.0));
        assert_frame(&tree, "blue", (48.0, 80.0, 40.0, 40.0));
        assert_frame(&tree, "green", (96.0, 80.0, 40.0, 40.0));
        assert_frame(&tree, "yellow", (144.0, 80.0, 40.0, 40.0));
        assert!(!tree.animated, "changing Orientation must not animate");

        assert!(core.component_event(switch, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);
        assert_frame(&tree, "red", (80.0, 0.0, 40.0, 40.0));
        assert_frame(&tree, "yellow", (80.0, 144.0, 40.0, 40.0));
        assert!(!tree.animated);
    }

    #[component]
    fn SpacingSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_stack_panel(StackPanelSettings::new().spacing(10.0_f32), |stack| {
                    stack
                        .child(view().label("s1").w(px(50.0)).h(px(50.0)))
                        .child(view().label("s2").w(px(50.0)).h(px(50.0)))
                        .child(view().label("s3").w(px(50.0)).h(px(50.0)))
                        .child(view().label("collapsed").w(px(50.0)).h(px(50.0)).hidden())
                        .child(view().label("s4").w(px(50.0)).h(px(50.0)))
                        .child(view().label("s5").w(px(50.0)).h(px(50.0)))
                        .child(view().label("s6").w(px(50.0)).h(px(50.0)))
                })
                .label("spaced")
                .w(px(50.0)),
            )
            .child(
                fluent_stack_panel(StackPanelSettings::new().spacing(-10.0_f32), |stack| {
                    stack
                        .child(view().label("n1").w(px(50.0)).h(px(50.0)))
                        .child(view().label("n2").w(px(50.0)).h(px(50.0)))
                        .child(view().label("n3").w(px(50.0)).h(px(50.0)))
                })
                .label("overlap")
                .w(px(50.0)),
            )
    }

    #[test]
    fn spacing_skips_hidden_children_and_may_be_negative() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<SpacingSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // Six visible 50 DIP children with 10 DIP gaps: 6 * 50 + 5 * 10 = 350.
        assert_frame(&tree, "spaced", (0.0, 0.0, 50.0, 350.0));
        assert_frame(&tree, "s1", (0.0, 0.0, 50.0, 50.0));
        assert_frame(&tree, "s2", (0.0, 60.0, 50.0, 50.0));
        assert_frame(&tree, "s3", (0.0, 120.0, 50.0, 50.0));
        // The collapsed child takes neither space nor a gap.
        assert_frame(&tree, "s4", (0.0, 180.0, 50.0, 50.0));
        assert_frame(&tree, "s5", (0.0, 240.0, 50.0, 50.0));
        assert_frame(&tree, "s6", (0.0, 300.0, 50.0, 50.0));

        // Negative spacing pulls children together: 50 + 40 + 40 = 130.
        assert_frame(&tree, "overlap", (0.0, 350.0, 50.0, 130.0));
        assert_frame(&tree, "n1", (0.0, 0.0, 50.0, 50.0));
        assert_frame(&tree, "n2", (0.0, 40.0, 50.0, 50.0));
        assert_frame(&tree, "n3", (0.0, 80.0, 50.0, 50.0));
        assert!(!tree.animated);
    }

    #[component]
    fn ChromeSpecimen() -> impl IntoElement {
        fluent_stack_panel(
            StackPanelSettings::new()
                .spacing(8.0_f32)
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
            |stack| {
                stack
                    .child(view().label("chrome-a").h(px(20.0)))
                    .child(view().label("chrome-b").h(px(30.0)))
            },
        )
        .label("chrome")
        .w(px(120.0))
        .h(px(100.0))
    }

    #[test]
    fn padding_border_background_and_corner_radius_apply_around_the_stack() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ChromeSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // 120 DIP minus 2 * (10 padding + 1 border) leaves 98 DIP at x = 11.
        // First child y = 11, second y = 11 + 20 + 8 = 39.
        assert_frame(&tree, "chrome-a", (11.0, 11.0, 98.0, 20.0));
        assert_frame(&tree, "chrome-b", (11.0, 39.0, 98.0, 30.0));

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
            "StackPanel clips content to its layout bounds"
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
        view().flex_col().items_start().child(
            fluent_stack_panel(
                StackPanelSettings::new().border_thickness_all(3.0_f32),
                |stack| stack.child(view().label("null-brush-child").w(px(40.0)).h(px(20.0))),
            )
            .label("null-brush"),
        )
    }

    #[test]
    fn null_border_brush_paints_nothing_but_still_reserves_layout_space() {
        let mut core = test_core();
        core.set_appearance(Appearance::Light);
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<NullBrushSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "null-brush", (0.0, 0.0, 46.0, 26.0));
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
    fn ConstrainedSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_stack_panel(StackPanelSettings::new(), |stack| {
                    stack
                        .child(view().label("tall-a").w(px(200.0)).h(px(40.0)))
                        .child(view().label("tall-b").w(px(200.0)).h(px(40.0)))
                        .child(view().label("tall-c").w(px(200.0)).h(px(40.0)))
                })
                .label("tall")
                .w(px(100.0))
                .h(px(50.0)),
            )
            .child(
                fluent_stack_panel(StackPanelSettings::new().horizontal(), |stack| {
                    stack
                        .child(view().label("wide-a").w(px(40.0)).h(px(10.0)))
                        .child(view().label("wide-b").w(px(40.0)).h(px(10.0)))
                        .child(view().label("wide-c").w(px(40.0)).h(px(10.0)))
                })
                .label("wide")
                .w(px(50.0))
                .h(px(20.0)),
            )
    }

    #[test]
    fn children_never_shrink_in_a_constrained_panel_and_overflow_is_clipped() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ConstrainedSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "tall", (0.0, 0.0, 100.0, 50.0));
        assert_frame(&tree, "tall-a", (0.0, 0.0, 200.0, 40.0));
        assert_frame(&tree, "tall-b", (0.0, 40.0, 200.0, 40.0));
        assert_frame(&tree, "tall-c", (0.0, 80.0, 200.0, 40.0));
        assert!(tree.style("tall").overflow_hidden);

        assert_frame(&tree, "wide", (0.0, 50.0, 50.0, 20.0));
        assert_frame(&tree, "wide-a", (0.0, 0.0, 40.0, 10.0));
        assert_frame(&tree, "wide-b", (40.0, 0.0, 40.0, 10.0));
        assert_frame(&tree, "wide-c", (80.0, 0.0, 40.0, 10.0));
        assert!(tree.style("wide").overflow_hidden);
        assert!(!tree.animated);
    }

    #[component]
    fn WrappingTextSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_stack_panel(StackPanelSettings::new().horizontal(), |stack| {
                    stack.child(fluent_text_block(
                        "A long wrapping sentence in a horizontal StackPanel should stay on one natural line",
                        TextBlockSettings::new().wrapping(TextWrapping::Wrap),
                    ))
                })
                .label("horizontal-text")
                .w(px(100.0)),
            )
            .child(
                fluent_stack_panel(StackPanelSettings::new(), |stack| {
                    stack.child(fluent_text_block(
                        "A long wrapping sentence in a vertical StackPanel wraps at the panel width",
                        TextBlockSettings::new().wrapping(TextWrapping::Wrap),
                    ))
                })
                .label("vertical-text")
                .w(px(100.0)),
            )
    }

    #[test]
    fn horizontal_stack_measures_wrapping_text_with_unbounded_width() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<WrappingTextSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        // The horizontal stack measures its child with unbounded width, so
        // wrapping text keeps its natural single-line width and overflows.
        let horizontal = tree.id("horizontal-text");
        let first_text = tree
            .first_text_in_subtree(horizontal)
            .expect("horizontal text node");
        let first = xywh(&tree.frame_of(first_text));
        assert!(
            first.2 > 300.0,
            "horizontal stack must measure wrapping text at its natural width, got {}",
            first.2
        );
        assert!(
            first.3 < 40.0,
            "horizontal stack text must stay on one line, got height {}",
            first.3
        );

        // The vertical stack constrains the child to the panel's inner width.
        let vertical = tree.id("vertical-text");
        let second_text = tree
            .first_text_in_subtree(vertical)
            .expect("vertical text node");
        let second = xywh(&tree.frame_of(second_text));
        assert!(
            second.2 <= 100.0 + EPSILON,
            "vertical stack must wrap text at the panel width, got {}",
            second.2
        );
        assert!(
            second.3 > 40.0,
            "vertical stack text must wrap onto multiple lines, got height {}",
            second.3
        );
        assert!(!tree.animated);
    }

    #[component]
    fn EmptySpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .child(fluent_stack_panel(StackPanelSettings::new(), |stack| stack).label("empty"))
            .child(
                fluent_stack_panel(
                    StackPanelSettings::new()
                        .padding_all(5.0_f32)
                        .border_thickness_all(1.0_f32)
                        .border_brush(AdaptiveColor::rgb(0x000000, 0xFFFFFF)),
                    |stack| stack,
                )
                .label("empty-chrome"),
            )
            .child(
                fluent_stack_panel(StackPanelSettings::new().spacing(10.0_f32), |stack| stack)
                    .label("empty-spaced"),
            )
            .child(
                fluent_stack_panel(
                    StackPanelSettings::new()
                        .horizontal()
                        .padding(Edges {
                            top: 2.0,
                            right: 6.0,
                            bottom: 8.0,
                            left: 4.0,
                        })
                        .border_thickness_all(1.0_f32),
                    |stack| stack,
                )
                .label("empty-edges"),
            )
    }

    #[test]
    fn empty_stack_panel_sizes_to_padding_and_border() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<EmptySpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_rect(&tree, "empty", (0.0, 0.0, 0.0, 0.0), EPSILON);
        // Padding 5 + border 1 on every side: 12 × 12.
        assert_frame(&tree, "empty-chrome", (0.0, 0.0, 12.0, 12.0));
        // Spacing with no children adds nothing.
        assert_rect(&tree, "empty-spaced", (0.0, 12.0, 0.0, 0.0), EPSILON);
        // Edges: (4 + 6) + 2 border = 12 wide; (2 + 8) + 2 border = 12 tall.
        assert_frame(&tree, "empty-edges", (0.0, 12.0, 12.0, 12.0));
        assert!(!tree.animated);
    }

    #[component]
    fn RtlSpecimen() -> impl IntoElement {
        view()
            .direction(LayoutDirection::Rtl)
            .w(px(300.0))
            .h(px(300.0))
            .child(
                fluent_stack_panel(
                    StackPanelSettings::new().horizontal().spacing(10.0_f32),
                    |stack| {
                        stack
                            .child(view().label("rtl-first").w(px(30.0)).h(px(20.0)))
                            .child(view().label("rtl-second").w(px(70.0)).h(px(20.0)))
                    },
                )
                .label("rtl-stack")
                .w(px(300.0))
                .h(px(20.0)),
            )
    }

    #[test]
    fn rtl_horizontal_stack_mirrors_children() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<RtlSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "rtl-stack", (0.0, 0.0, 300.0, 20.0));
        // Right-to-left: the first child starts at the right edge, the second
        // follows after the 10 DIP spacing.
        assert_frame(&tree, "rtl-first", (270.0, 0.0, 30.0, 20.0));
        assert_frame(&tree, "rtl-second", (190.0, 0.0, 70.0, 20.0));
        assert!(!tree.animated);
    }

    #[component]
    fn CrossAxisAlignmentSpecimen() -> impl IntoElement {
        fluent_stack_panel(StackPanelSettings::new(), |stack| {
            stack
                .child(view().label("stretch").h(px(20.0)))
                .child(view().label("explicit").w(px(80.0)).h(px(20.0)))
                .child(
                    view()
                        .label("centered")
                        .w(px(80.0))
                        .h(px(20.0))
                        .self_center(),
                )
        })
        .label("cross-axis")
        .w(px(200.0))
    }

    #[test]
    fn cross_axis_stretches_auto_children_and_keeps_explicit_sizes_at_start() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<CrossAxisAlignmentSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "cross-axis", (0.0, 0.0, 200.0, 60.0));
        // Auto-sized children stretch to the inner width.
        assert_frame(&tree, "stretch", (0.0, 0.0, 200.0, 20.0));
        // Explicit cross sizes keep their size at the start (documented NSH
        // difference from WinUI's centered Stretch); `.self_center()` centers.
        assert_frame(&tree, "explicit", (0.0, 20.0, 80.0, 20.0));
        assert_frame(&tree, "centered", (60.0, 40.0, 80.0, 20.0));
        assert!(!tree.animated);
    }

    #[component]
    fn NestedSpecimen() -> impl IntoElement {
        fluent_stack_panel(
            StackPanelSettings::new().horizontal().spacing(10.0_f32),
            |stack| {
                stack
                    .child(
                        fluent_stack_panel(StackPanelSettings::new().spacing(5.0_f32), |inner| {
                            inner
                                .child(view().label("nested-a").h(px(20.0)))
                                .child(view().label("nested-b").h(px(20.0)))
                        })
                        .label("nested")
                        .w(px(40.0))
                        .h(px(60.0)),
                    )
                    .child(view().label("sibling").w(px(50.0)).h(px(20.0)))
            },
        )
        .label("outer")
        .w(px(200.0))
        .h(px(80.0))
    }

    #[test]
    fn nested_stack_panels_lay_out_in_their_slots() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<NestedSpecimen>(|| ()));
        flush(&mut core, &mut tree);

        assert_frame(&tree, "outer", (0.0, 0.0, 200.0, 80.0));
        assert_frame(&tree, "nested", (0.0, 0.0, 40.0, 60.0));
        assert_frame(&tree, "nested-a", (0.0, 0.0, 40.0, 20.0));
        assert_frame(&tree, "nested-b", (0.0, 25.0, 40.0, 20.0));
        assert_frame(&tree, "sibling", (50.0, 0.0, 50.0, 20.0));
        assert!(!tree.animated);
    }

    #[component]
    fn ReactiveStyleSpecimen() -> impl IntoElement {
        let spacing = signal(0.0_f32);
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
                fluent_stack_panel(
                    StackPanelSettings::new()
                        .spacing(spacing)
                        .padding(padding_prop)
                        .border_thickness(border_prop)
                        .border_brush(AdaptiveColor::rgb(0x000000, 0xFFFFFF))
                        .corner_radius(corner_prop)
                        .background(background),
                    |stack| {
                        stack
                            .child(view().label("r-a").w(px(40.0)).h(px(30.0)))
                            .child(view().label("r-b").w(px(40.0)).h(px(30.0)))
                            .child(view().label("r-c").w(px(40.0)).h(px(30.0)))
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
                        spacing.set(10.0);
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
        assert_frame(&tree, "r-b", (0.0, 30.0, 40.0, 30.0));
        assert_frame(&tree, "r-c", (0.0, 60.0, 40.0, 30.0));
        assert_eq!(
            tree.style("reactive-style").background,
            Color::rgba(255, 0, 0, 255)
        );
        assert!(!tree.animated);

        let restyle = tree.id("Restyle");
        assert!(core.component_event(restyle, EventKind::Press, &EventPayload::None));
        flush(&mut core, &mut tree);

        // Border 2 + padding 6 = 8 DIP inset; children 40 × 30, spacing 10.
        assert_frame(&tree, "r-a", (8.0, 8.0, 40.0, 30.0));
        assert_frame(&tree, "r-b", (8.0, 48.0, 40.0, 30.0));
        assert_frame(&tree, "r-c", (8.0, 88.0, 40.0, 30.0));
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
}
