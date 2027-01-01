//! WinUI's `Viewbox`: scales its single child to fit the space available to
//! it, according to `Stretch` and `StretchDirection`.
//!
//! `Viewbox` derives from `FrameworkElement`, not `Control`: it has no
//! template, visual states, focus handling or animation of its own. It
//! measures its child with unbounded space, computes a scale factor from the
//! fit between that natural size and its own available space, and draws the
//! child through a `ScaleTransform` anchored at the top-left corner. The
//! scaled result is centered in a larger slot and clipped at the top-left of
//! a smaller one.
//!
//! NSH's layout is CSS/Taffy based and does not expose a measure/arrange
//! override. This module measures the child in an out-of-flow `max-content`
//! grid layer, observes the layer's natural size and the root's laid-out slot
//! through `watch_measure`, and applies the resulting scale as a top-left
//! transform over an in-flow sizer. The sizer reports the scaled size on
//! auto axes, the natural size on constrained axes, and the fit size asked
//! for by the other axis when a maximum first clamped the slot below the
//! sizer, so the parent's constraint stays visible in the root's slot and
//! can be relaxed later. When both axes were clamped at once, both report
//! the natural size so relaxing both maxima can restore the natural fit.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use nsh_core::element::{AnyElement, Element, Styled, element_ref, watch_measure};
use nsh_core::prelude::*;

/// Layout rounding tolerance, in DIPs, when deciding whether an axis of the
/// laid-out slot took the size reported by the sizer or was constrained by
/// its parent or an explicit size. NSH rounds layout to device pixels, which
/// is at most half a DIP at common scale factors; one DIP also absorbs the
/// star-track rounding seen in other controls.
const LAYOUT_TOLERANCE: f32 = 1.0;

/// Content length close enough to zero for WinUI's `IsCloseReal(content, 0)`.
const ZERO_CONTENT_EPSILON: f32 = 1e-5;

/// How the child is scaled to fill the Viewbox's available space.
///
/// Matches WinUI's `Stretch`; the default is `Uniform`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Stretch {
    /// Draw the child at its natural size, without scaling.
    None,
    /// Scale width and height independently to fill the available space.
    Fill,
    /// Scale uniformly so the whole child fits (the default).
    #[default]
    Uniform,
    /// Scale uniformly so the child fills the available space, cropping the
    /// overflow along the axis that does not fit.
    UniformToFill,
}

/// Whether the Viewbox may scale its child up, down, or both.
///
/// Matches WinUI's `StretchDirection`; the default is `Both`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StretchDirection {
    /// Scale in both directions (the default).
    #[default]
    Both,
    /// Only scale the child up (`scale >= 1`).
    UpOnly,
    /// Only scale the child down (`scale <= 1`).
    DownOnly,
}

/// Settings of a [`fluent_viewbox`].
///
/// `Stretch` and `StretchDirection` are reactive and can be driven by
/// signals. `Child` is the element passed to [`fluent_viewbox`]; pass `None`
/// through [`fluent_viewbox_empty`] for the null child of WinUI's default.
#[derive(Clone, Copy, Debug)]
pub struct ViewboxSettings {
    /// `Stretch`: how the child is fitted. Default `Uniform`.
    pub stretch: Prop<Stretch>,
    /// `StretchDirection`: which scaling directions are allowed. Default
    /// `Both`.
    pub stretch_direction: Prop<StretchDirection>,
}

impl Default for ViewboxSettings {
    fn default() -> Self {
        Self {
            stretch: Prop::from(Stretch::Uniform),
            stretch_direction: Prop::from(StretchDirection::Both),
        }
    }
}

impl ViewboxSettings {
    /// The default settings: `Stretch = Uniform`, `StretchDirection = Both`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `Stretch`. Reactive.
    pub fn stretch(mut self, stretch: impl Into<Prop<Stretch>>) -> Self {
        self.stretch = stretch.into();
        self
    }

    /// Sets `StretchDirection`. Reactive.
    pub fn stretch_direction(mut self, direction: impl Into<Prop<StretchDirection>>) -> Self {
        self.stretch_direction = direction.into();
        self
    }
}

/// WinUI's `Viewbox` around one child.
///
/// The child is measured with unbounded space (its natural size), then scaled
/// by `Stretch` / `StretchDirection` to fit the size of the returned element.
/// The returned element is a normal `impl Element + Styled`: give it an
/// explicit `.w()` / `.h()` (like the Gallery sample's size sliders), let a
/// parent stretch it, or leave it auto to take the scaled natural size.
///
/// ```ignore
/// use fluent_nsh::controls::{Stretch, ViewboxSettings, fluent_viewbox};
///
/// let scaled = fluent_viewbox(
///     ViewboxSettings::new().stretch(Stretch::Uniform),
///     view().w(px(400.0)).h(px(100.0)),
/// )
/// .w(px(200.0))
/// .h(px(200.0));
/// ```
pub fn fluent_viewbox(
    settings: ViewboxSettings,
    child: impl Element + Styled,
) -> impl Element + Styled {
    build_viewbox(settings, Some(child.into_element()))
}

/// WinUI `Viewbox` with a null child.
///
/// It reports `0 × 0` natural content with no child to paint, while still
/// laying out as an empty scaler with the requested `Stretch` and
/// `StretchDirection`.
pub fn fluent_viewbox_empty(settings: ViewboxSettings) -> impl Element + Styled {
    build_viewbox(settings, None)
}

/// The official `CViewbox::ComputeScaleFactor`.
///
/// `available` uses infinite lengths for unconstrained axes (WinUI's
/// `availableSize`), and `content` is the child's natural desired size.
fn compute_scale_factor(
    available: Size<f32>,
    content: Size<f32>,
    stretch: Stretch,
    direction: StretchDirection,
) -> Size<f32> {
    let mut scale_x = 1.0_f32;
    let mut scale_y = 1.0_f32;
    let width_constrained = available.width.is_finite();
    let height_constrained = available.height.is_finite();
    if stretch != Stretch::None && (width_constrained || height_constrained) {
        scale_x = if content.width.abs() <= ZERO_CONTENT_EPSILON {
            0.0
        } else {
            available.width / content.width
        };
        scale_y = if content.height.abs() <= ZERO_CONTENT_EPSILON {
            0.0
        } else {
            available.height / content.height
        };
        if !width_constrained {
            scale_x = scale_y;
        } else if !height_constrained {
            scale_y = scale_x;
        } else {
            match stretch {
                Stretch::Uniform => {
                    let scale = scale_x.min(scale_y);
                    scale_x = scale;
                    scale_y = scale;
                }
                Stretch::UniformToFill => {
                    let scale = scale_x.max(scale_y);
                    scale_x = scale;
                    scale_y = scale;
                }
                Stretch::Fill | Stretch::None => {}
            }
        }
        match direction {
            StretchDirection::UpOnly => {
                scale_x = scale_x.max(1.0);
                scale_y = scale_y.max(1.0);
            }
            StretchDirection::DownOnly => {
                scale_x = scale_x.min(1.0);
                scale_y = scale_y.min(1.0);
            }
            StretchDirection::Both => {}
        }
    }
    // WinUI asserts that the computed scale is finite. Guard against a
    // non-finite or zero-ish content measurement from an unusual layout.
    let finite = |value: f32, fallback: f32| {
        if value.is_finite() { value } else { fallback }
    };
    Size {
        width: finite(scale_x, 1.0),
        height: finite(scale_y, 1.0),
    }
}

/// Non-finite or negative lengths rest at `0` before scaling.
fn content_length(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Finite non-negative length for a style value.
fn non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Alignment offset of the scaled child inside the Viewbox's slot.
///
/// WinUI's default `HorizontalAlignment` / `VerticalAlignment` is `Stretch`.
/// `ComputeAlignmentOffset` centers the returned ink size in the client slot,
/// and degenerates `Stretch` to left/top when the ink overflows the slot.
fn alignment_offset(client: f32, ink: f32) -> f32 {
    if ink > client {
        0.0
    } else {
        (client - ink) / 2.0
    }
}

/// Tracks how the measured slot relates to the sizer reported to the parent.
#[derive(Default)]
struct LayoutState {
    last_natural: Size<f32>,
    last_frame: Size<f32>,
    width_constrained: bool,
    height_constrained: bool,
    // A maximum first clamped this axis below the sizer (fixed height 200
    // with MaxWidth 200 or 100, say: the height asks for a 400-wide fit and
    // the maximum clamps the slot below it, even when the maximum starts at
    // or below the natural width). The axis reports the fit target derived
    // from the other axis instead of the natural size, so a relaxed maximum
    // lets the slot grow again; with no other constrained axis the target is
    // the natural size.
    width_use_fit_target: bool,
    height_use_fit_target: bool,
}

fn size_of_points(size: Size<Points>) -> Size<f32> {
    Size {
        width: size.width.0,
        height: size.height.0,
    }
}

fn build_viewbox(settings: ViewboxSettings, child: Option<AnyElement>) -> impl Element + Styled {
    let root_ref = element_ref();
    let stage_ref = element_ref();

    let natural = signal(Size {
        width: px(0.0),
        height: px(0.0),
    });
    let frame = signal(Size {
        width: px(0.0),
        height: px(0.0),
    });
    let sizer_width = signal(0.0_f32);
    let sizer_height = signal(0.0_f32);
    let scale_x = signal(1.0_f32);
    let scale_y = signal(1.0_f32);
    let offset_x = signal(0.0_f32);
    let offset_y = signal(0.0_f32);
    let state = Rc::new(RefCell::new(LayoutState::default()));
    // The sizer dimensions the style bindings last applied, for the next
    // layout pass. A watch handler's effect can update the target sizer
    // before the next layout, so the target signals alone cannot tell us what
    // produced an observed frame.
    let applied_sizer_width = Rc::new(Cell::new(0.0_f32));
    let applied_sizer_height = Rc::new(Cell::new(0.0_f32));

    // The sizer values the layout pass that produced the root frame used.
    // Measure watches run after layout, and a watch handler's effect may
    // update the sizer for the next pass, so the root watch snapshots the
    // applied values before any watch in the round triggers a style update.
    let observed_sizer_width = Rc::new(Cell::new(0.0_f32));
    let observed_sizer_height = Rc::new(Cell::new(0.0_f32));

    // The root's own frame is the layout slot the parent (or an explicit
    // width / height) gave the Viewbox. Registered before the stage watch so
    // it sees the sizer values that pass used.
    let snapshot_width = observed_sizer_width.clone();
    let snapshot_height = observed_sizer_height.clone();
    let applied_width_watch = applied_sizer_width.clone();
    let applied_height_watch = applied_sizer_height.clone();
    watch_measure(
        move || root_ref.node(),
        move |measurement: &Measurement, _root: Size<Points>| {
            let size = measurement.frame.size;
            snapshot_width.set(applied_width_watch.get());
            snapshot_height.set(applied_height_watch.get());
            if frame.get_untracked() != size {
                frame.set(size);
            }
        },
    );
    // The stage holds the child in a max-content grid cell, so the child is
    // measured with unbounded space and keeps its natural desired size. Its
    // scale transform does not affect its layout frame.
    watch_measure(
        move || stage_ref.node(),
        move |measurement: &Measurement, _root: Size<Points>| {
            let size = measurement.frame.size;
            if natural.get_untracked() != size {
                natural.set(size);
            }
        },
    );

    let applied_width_effect = observed_sizer_width.clone();
    let applied_height_effect = observed_sizer_height.clone();
    effect(move || {
        let content = size_of_points(natural.get());
        let observed = size_of_points(frame.get());
        let stretch = settings.stretch.get();
        let direction = settings.stretch_direction.get();
        let applied_width = applied_width_effect.get();
        let applied_height = applied_height_effect.get();
        let content = Size {
            width: content_length(content.width),
            height: content_length(content.height),
        };

        let (width_constrained, height_constrained, width_use_fit_target, height_use_fit_target) = {
            let mut state = state.borrow_mut();
            // A CSS/Taffy layout has no separate available-size pass here:
            // an axis that the parent stretches (or an explicit width /
            // height or a max/min constraint on the root) gives the root a
            // size different from the sizer used by the pass that produced
            // the frame; an auto axis makes the root exactly the sizer's
            // size (up to layout rounding). On a constrained axis the sizer
            // normally reports the natural size instead of the scaled one,
            // so the root's frame keeps tracking the constraint: when the
            // constraint is relaxed (MaxWidth 200 -> 400, say) the slot
            // grows with the natural sizer and the observed frame changes,
            // which restores the natural scale. When an axis first becomes
            // constrained by a maximum clamping the slot below the sizer
            // (fixed height 200 forcing a 400-wide fit under MaxWidth 200 or
            // 100, say), it is recorded separately: there the natural size
            // would shrink the slot below the maximum and pin the scale, so
            // the axis keeps reporting the other axis's fit target instead.
            // Only the first transition records this, so an explicit or
            // fixed slot resized later (already constrained from its first
            // layout) keeps reporting the natural size. Sticky flags remember
            // an axis once observed constrained or fit-targeted, so it is not
            // misread when a rounded size or a fully filled slot happens to
            // equal the sizer.
            if observed != state.last_frame || content != state.last_natural {
                if (observed.width - applied_width).abs() > LAYOUT_TOLERANCE {
                    if !state.width_constrained && observed.width + LAYOUT_TOLERANCE < applied_width
                    {
                        state.width_use_fit_target = true;
                    }
                    state.width_constrained = true;
                }
                if (observed.height - applied_height).abs() > LAYOUT_TOLERANCE {
                    if !state.height_constrained
                        && observed.height + LAYOUT_TOLERANCE < applied_height
                    {
                        state.height_use_fit_target = true;
                    }
                    state.height_constrained = true;
                }
                state.last_frame = observed;
                state.last_natural = content;
            }
            (
                state.width_constrained,
                state.height_constrained,
                state.width_use_fit_target,
                state.height_use_fit_target,
            )
        };

        let available = Size {
            width: if width_constrained {
                observed.width
            } else {
                f32::INFINITY
            },
            height: if height_constrained {
                observed.height
            } else {
                f32::INFINITY
            },
        };
        let scale = compute_scale_factor(available, content, stretch, direction);
        let scaled = Size {
            width: non_negative(content.width * scale.width),
            height: non_negative(content.height * scale.height),
        };
        // The size each axis would take from the fit the other constraint
        // asks for, with this axis treated as unconstrained. Used when a
        // maximum clamped a fit target larger than the natural size.
        let free_width_scale = compute_scale_factor(
            Size {
                width: f32::INFINITY,
                height: available.height,
            },
            content,
            stretch,
            direction,
        )
        .width;
        let free_height_scale = compute_scale_factor(
            Size {
                width: available.width,
                height: f32::INFINITY,
            },
            content,
            stretch,
            direction,
        )
        .height;
        // A constrained axis reports the natural size so its slot still
        // reflects the parent's constraint (and a relaxation of that
        // constraint grows the slot). When a maximum first clamped the slot
        // below the sizer, it reports the fit target derived from the other
        // axis instead, so the slot stays at the maximum and follows it when
        // relaxed. If both axes were clamped at once, deriving each from the
        // other would feed the shrunk slot back into both targets and keep
        // them at the old maximum; report the natural size on both instead
        // so relaxing both maxima can grow the slot back to the natural size.
        // An unconstrained axis reports the scaled size, so an auto-sized
        // Viewbox takes the size WinUI's MeasureOverride would return.
        let both_use_fit_target = width_use_fit_target && height_use_fit_target;
        let width_report = if both_use_fit_target {
            content.width
        } else if width_use_fit_target {
            non_negative(content.width * free_width_scale)
        } else if width_constrained {
            content.width
        } else {
            scaled.width
        };
        let height_report = if both_use_fit_target {
            content.height
        } else if height_use_fit_target {
            non_negative(content.height * free_height_scale)
        } else if height_constrained {
            content.height
        } else {
            scaled.height
        };
        let reported = Size {
            width: width_report,
            height: height_report,
        };
        // NSH rounds every frame's edges to device pixels in the layout
        // root's coordinates, so the natural size a child reports depends on
        // the fractional part of its containing block's position. A
        // fractional alignment offset feeds that rounding back into the
        // natural size: a 14 DIP text (16.8 DIP tall before rounding) reports
        // 16 or 17 DIP tall depending on where the stage lands, which moves
        // the centered offset and flips the height again on the next layout
        // round. Snapping the offset to whole device pixels keeps the stage's
        // fractional position fixed across slot changes, so the natural size
        // settles instead of oscillating.
        let snap = |value: f32| round_to_nearest_pixel(px(value)).0;
        let offset = Size {
            width: snap(alignment_offset(observed.width, scaled.width)),
            height: snap(alignment_offset(observed.height, scaled.height)),
        };

        if sizer_width.get_untracked() != reported.width {
            sizer_width.set(reported.width);
        }
        if sizer_height.get_untracked() != reported.height {
            sizer_height.set(reported.height);
        }
        if scale_x.get_untracked() != scale.width {
            scale_x.set(scale.width);
        }
        if scale_y.get_untracked() != scale.height {
            scale_y.set(scale.height);
        }
        if offset_x.get_untracked() != offset.width {
            offset_x.set(offset.width);
        }
        if offset_y.get_untracked() != offset.height {
            offset_y.set(offset.height);
        }
    });

    // In-flow sizer: reports the scaled child size on auto axes so an
    // auto-sized Viewbox takes the scaled size, the natural size on
    // constrained axes so the root's slot keeps reflecting the constraint,
    // and the other axis's fit target when a maximum first clamped the slot
    // below the sizer. It is hidden: laid out, not painted, hit or announced.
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

    // Out-of-flow stage: natural child size, scaled around the top-left
    // corner, placed at the alignment offset inside the root slot.
    let stage = view()
        .absolute()
        .left(move || px(non_negative(offset_x.get())))
        .top(move || px(non_negative(offset_y.get())))
        .grid()
        .grid_template_columns("max-content")
        .grid_template_rows("max-content")
        .items_start()
        .app_class(Some("justify-items-start".into()))
        .origin_top_left()
        .scale_x(move || scale_x.get())
        .scale_y(move || scale_y.get())
        .element_ref(&stage_ref);
    let stage = if let Some(child) = child {
        stage.child(child)
    } else {
        stage
    };

    // The root clips to its layout slot, matching WinUI's layout clip when
    // the scaled child overflows (for example `UniformToFill`).
    view()
        .relative()
        .flex_none()
        .overflow_hidden()
        .element_ref(&root_ref)
        .child(sizer)
        .child(stage)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::{
        BorderSettings, TextAlignment, TextBlockSettings, TextWrapping, fluent_border,
        fluent_text_block,
    };
    use nsh_core::{
        ApproxTextEngine, Core, EventKind, EventPayload, MountItem, Points, Size, Transform,
        TransformKind, TransformOrigin, element::ImageSrc, element::Root,
    };
    use std::collections::HashMap;

    #[derive(Clone, Copy)]
    struct StyleSample {
        opacity: f32,
        overflow_hidden: bool,
        hidden: bool,
        transform: Transform,
        transform_origin: TransformOrigin,
    }

    impl Default for StyleSample {
        fn default() -> Self {
            Self {
                opacity: 1.0,
                overflow_hidden: false,
                hidden: false,
                transform: Transform::IDENTITY,
                transform_origin: TransformOrigin::CENTER,
            }
        }
    }

    #[derive(Default)]
    struct Tree {
        labels: HashMap<u32, String>,
        frames: HashMap<u32, Bounds<Points>>,
        styles: HashMap<u32, StyleSample>,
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
                                opacity: style.opacity,
                                overflow_hidden: style.overflow_hidden,
                                hidden: style.hidden,
                                transform: style.transform,
                                transform_origin: style.transform_origin,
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

        fn style_of(&self, id: u32) -> StyleSample {
            self.styles.get(&id).copied().unwrap_or_default()
        }

        fn parent_of(&self, id: u32) -> u32 {
            *self
                .parents
                .get(&id)
                .unwrap_or_else(|| panic!("node {id:?} has no parent"))
        }

        /// child -> stage (max-content grid layer) -> Viewbox root.
        fn stage_of(&self, label: &str) -> u32 {
            self.parent_of(self.id(label))
        }

        fn root_of(&self, label: &str) -> u32 {
            self.parent_of(self.stage_of(label))
        }

        /// The hidden in-flow sizer is the root's other child.
        fn sizer_of(&self, root: u32) -> u32 {
            let children = self
                .children
                .get(&root)
                .unwrap_or_else(|| panic!("root {root:?} has no children"));
            assert_eq!(children.len(), 2, "root must have sizer and stage");
            children
                .iter()
                .copied()
                .find(|id| self.style_of(*id).opacity == 0.0)
                .expect("sizer is the transparent root child")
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

    fn assert_rect(tree: &Tree, id: u32, expected: (f32, f32, f32, f32), what: &str) {
        let actual = xywh(&tree.frame_of(id));
        let close = |a: f32, b: f32| (a - b).abs() <= 1.0;
        assert!(
            close(actual.0, expected.0)
                && close(actual.1, expected.1)
                && close(actual.2, expected.2)
                && close(actual.3, expected.3),
            "{what}: {actual:?} vs {expected:?}"
        );
    }

    fn stage_scale(tree: &Tree, stage: u32) -> (f32, f32) {
        let mut sx = 1.0;
        let mut sy = 1.0;
        for op in tree.style_of(stage).transform.ops() {
            match op.kind {
                TransformKind::Scale => {
                    sx = op.value;
                    sy = op.value;
                }
                TransformKind::ScaleX => sx = op.value,
                TransformKind::ScaleY => sy = op.value,
                _ => {}
            }
        }
        (sx, sy)
    }

    fn settle(core: &mut Core<ApproxTextEngine>, tree: &mut Tree) {
        for _ in 0..8 {
            let mut events = Vec::new();
            core.take_events(&mut events);
            let mut batches = 0;
            while let Some(batch) = core.commit() {
                batches += 1;
                tree.apply(&batch.items);
            }
            if batches == 0 {
                break;
            }
        }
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

    fn origin_is_top_left(origin: TransformOrigin) -> bool {
        let rem = px(16.0);
        let base = AbsoluteLength::Points(Points(100.0));
        origin.x.to_points(base, rem) == Points(0.0) && origin.y.to_points(base, rem) == Points(0.0)
    }

    #[test]
    fn settings_and_scale_factor_follow_winui() {
        let runtime = nsh_core::element::Runtime::default();
        let _entered = runtime.enter();
        let defaults = ViewboxSettings::new();
        assert_eq!(defaults.stretch.get_untracked(), Stretch::Uniform);
        assert_eq!(
            defaults.stretch_direction.get_untracked(),
            StretchDirection::Both
        );
        assert_eq!(Stretch::default(), Stretch::Uniform);
        assert_eq!(StretchDirection::default(), StretchDirection::Both);

        let settings = ViewboxSettings::new()
            .stretch(Stretch::UniformToFill)
            .stretch_direction(StretchDirection::UpOnly);
        assert_eq!(settings.stretch.get_untracked(), Stretch::UniformToFill);
        assert_eq!(
            settings.stretch_direction.get_untracked(),
            StretchDirection::UpOnly
        );

        let content = Size {
            width: 400.0,
            height: 100.0,
        };
        let frame_box = Size {
            width: 200.0,
            height: 100.0,
        };
        let both =
            |stretch| compute_scale_factor(frame_box, content, stretch, StretchDirection::Both);
        assert_eq!(
            both(Stretch::None),
            Size {
                width: 1.0,
                height: 1.0
            }
        );
        assert_eq!(
            both(Stretch::Fill),
            Size {
                width: 0.5,
                height: 1.0
            }
        );
        assert_eq!(
            both(Stretch::Uniform),
            Size {
                width: 0.5,
                height: 0.5
            }
        );
        assert_eq!(
            both(Stretch::UniformToFill),
            Size {
                width: 1.0,
                height: 1.0
            }
        );

        // One constrained axis copies its scale to the unconstrained one.
        let width_only = Size {
            width: 200.0,
            height: f32::INFINITY,
        };
        assert_eq!(
            compute_scale_factor(width_only, content, Stretch::Fill, StretchDirection::Both),
            Size {
                width: 0.5,
                height: 0.5
            }
        );
        let height_only = Size {
            width: f32::INFINITY,
            height: 100.0,
        };
        assert_eq!(
            compute_scale_factor(height_only, content, Stretch::Fill, StretchDirection::Both),
            Size {
                width: 1.0,
                height: 1.0
            }
        );
        // Neither axis constrained: no scaling at all.
        let unconstrained = Size {
            width: f32::INFINITY,
            height: f32::INFINITY,
        };
        assert_eq!(
            compute_scale_factor(
                unconstrained,
                content,
                Stretch::Uniform,
                StretchDirection::UpOnly
            ),
            Size {
                width: 1.0,
                height: 1.0
            }
        );

        // StretchDirection clamps after the stretch factor is chosen.
        let small = Size {
            width: 200.0,
            height: 50.0,
        };
        assert_eq!(
            compute_scale_factor(small, content, Stretch::Uniform, StretchDirection::UpOnly),
            Size {
                width: 1.0,
                height: 1.0
            }
        );
        let large = Size {
            width: 800.0,
            height: 200.0,
        };
        assert_eq!(
            compute_scale_factor(large, content, Stretch::Uniform, StretchDirection::DownOnly),
            Size {
                width: 1.0,
                height: 1.0
            }
        );

        // Zero-size content uses WinUI's close-to-zero branch; UpOnly can
        // still lift a zero factor to 1.
        let zero = Size {
            width: 0.0,
            height: 100.0,
        };
        assert_eq!(
            compute_scale_factor(frame_box, zero, Stretch::Fill, StretchDirection::Both),
            Size {
                width: 0.0,
                height: 1.0
            }
        );
        assert_eq!(
            compute_scale_factor(frame_box, zero, Stretch::Uniform, StretchDirection::UpOnly),
            Size {
                width: 1.0,
                height: 1.0
            }
        );

        assert_eq!(alignment_offset(200.0, 100.0), 50.0);
        assert_eq!(alignment_offset(200.0, 200.0), 0.0);
        assert_eq!(alignment_offset(100.0, 200.0), 0.0);
    }

    #[component]
    fn ExplicitBoxSpecimen() -> impl IntoElement {
        fluent_viewbox(
            ViewboxSettings::new(),
            view().label("art").w(px(400.0)).h(px(100.0)),
        )
        .w(px(200.0))
        .h(px(200.0))
    }

    #[test]
    fn uniform_scales_child_into_an_explicit_box_and_centers_it() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ExplicitBoxSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let stage = tree.stage_of("art");
        let root = tree.root_of("art");
        let sizer = tree.sizer_of(root);

        assert_rect(&tree, root, (0.0, 0.0, 200.0, 200.0), "Viewbox root");
        assert_rect(&tree, stage, (0.0, 75.0, 400.0, 100.0), "stage");
        // Both axes are constrained, so the sizer reports the natural size
        // and the root's slot keeps tracking the explicit box.
        assert_rect(&tree, sizer, (0.0, 0.0, 400.0, 100.0), "sizer");
        assert_eq!(stage_scale(&tree, stage), (0.5, 0.5));
        assert!(
            origin_is_top_left(tree.style_of(stage).transform_origin),
            "scale must be anchored at the top-left corner"
        );
        assert_eq!(
            tree.style_of(sizer).opacity,
            0.0,
            "the in-flow sizer must not paint"
        );
        assert!(!tree.style_of(sizer).hidden);
        assert!(
            tree.style_of(root).overflow_hidden,
            "the root clips the scaled child to its layout slot"
        );
        assert!(
            !tree.animated,
            "Viewbox must not emit animation mount items"
        );
    }

    #[component]
    fn StretchReactiveSpecimen() -> impl IntoElement {
        let stretch = signal(Stretch::Uniform);
        let direction = signal(StretchDirection::Both);
        view()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new()
                        .stretch(stretch)
                        .stretch_direction(direction),
                    view().label("art").w(px(200.0)).h(px(100.0)),
                )
                .w(px(300.0))
                .h(px(300.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Fill")
                    .on_press(move || stretch.set(Stretch::Fill)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("UniformToFill")
                    .on_press(move || stretch.set(Stretch::UniformToFill)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("None")
                    .on_press(move || stretch.set(Stretch::None)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Uniform")
                    .on_press(move || stretch.set(Stretch::Uniform)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("DownOnly")
                    .on_press(move || direction.set(StretchDirection::DownOnly)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("UpOnly")
                    .on_press(move || direction.set(StretchDirection::UpOnly)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Both")
                    .on_press(move || direction.set(StretchDirection::Both)),
            )
    }

    fn press(core: &mut Core<ApproxTextEngine>, tree: &mut Tree, label: &str) {
        let id = tree.id(label);
        assert!(core.component_event(id, EventKind::Press, &EventPayload::None));
        settle(core, tree);
    }

    #[test]
    fn stretch_and_direction_are_reactive_without_animation() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<StretchReactiveSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let stage = tree.stage_of("art");
        assert_rect(&tree, stage, (0.0, 75.0, 200.0, 100.0), "Uniform stage");
        assert_eq!(stage_scale(&tree, stage), (1.5, 1.5));
        let sizer = tree.sizer_of(tree.root_of("art"));
        // Both axes are constrained by the explicit 300 × 300 box, so the
        // sizer stays at the natural 200 × 100 size.
        assert_rect(&tree, sizer, (0.0, 0.0, 200.0, 100.0), "Uniform sizer");
        assert!(!tree.animated);

        press(&mut core, &mut tree, "Fill");
        let stage = tree.stage_of("art");
        assert_rect(&tree, stage, (0.0, 0.0, 200.0, 100.0), "Fill stage");
        assert_eq!(stage_scale(&tree, stage), (1.5, 3.0));
        assert_rect(
            &tree,
            tree.sizer_of(tree.root_of("art")),
            (0.0, 0.0, 200.0, 100.0),
            "Fill sizer",
        );

        press(&mut core, &mut tree, "UniformToFill");
        let stage = tree.stage_of("art");
        assert_rect(
            &tree,
            stage,
            (0.0, 0.0, 200.0, 100.0),
            "UniformToFill stage",
        );
        assert_eq!(stage_scale(&tree, stage), (3.0, 3.0));
        assert_rect(
            &tree,
            tree.sizer_of(tree.root_of("art")),
            (0.0, 0.0, 200.0, 100.0),
            "UniformToFill sizer",
        );

        press(&mut core, &mut tree, "None");
        let stage = tree.stage_of("art");
        assert_rect(&tree, stage, (50.0, 100.0, 200.0, 100.0), "None stage");
        assert_eq!(stage_scale(&tree, stage), (1.0, 1.0));
        assert_rect(
            &tree,
            tree.sizer_of(tree.root_of("art")),
            (0.0, 0.0, 200.0, 100.0),
            "None sizer",
        );

        press(&mut core, &mut tree, "Uniform");
        // DownOnly clamps the 1.5 Uniform factor to 1: natural size,
        // centered in the 300 × 300 slot.
        press(&mut core, &mut tree, "DownOnly");
        let stage = tree.stage_of("art");
        assert_rect(&tree, stage, (50.0, 100.0, 200.0, 100.0), "DownOnly stage");
        assert_eq!(stage_scale(&tree, stage), (1.0, 1.0));

        // UpOnly leaves the 1.5 factor of a larger slot alone.
        press(&mut core, &mut tree, "UpOnly");
        let stage = tree.stage_of("art");
        assert_rect(&tree, stage, (0.0, 75.0, 200.0, 100.0), "UpOnly stage");
        assert_eq!(stage_scale(&tree, stage), (1.5, 1.5));

        press(&mut core, &mut tree, "Both");
        let stage = tree.stage_of("art");
        assert_eq!(stage_scale(&tree, stage), (1.5, 1.5));
        assert!(
            !tree.animated,
            "reactive stretch and direction changes must not animate"
        );
    }

    #[component]
    fn WidthStretchSpecimen() -> impl IntoElement {
        view().flex_col().w(px(300.0)).child(fluent_viewbox(
            ViewboxSettings::new(),
            view().label("art").w(px(100.0)).h(px(50.0)),
        ))
    }

    #[component]
    fn UpOnlySmallBoxSpecimen() -> impl IntoElement {
        fluent_viewbox(
            ViewboxSettings::new().stretch_direction(StretchDirection::UpOnly),
            view().label("art").w(px(100.0)).h(px(50.0)),
        )
        .w(px(50.0))
        .h(px(50.0))
    }

    #[component]
    fn WidthExplicitAutoHeightSpecimen() -> impl IntoElement {
        fluent_viewbox(
            ViewboxSettings::new(),
            view().label("art").w(px(100.0)).h(px(50.0)),
        )
        .w(px(300.0))
    }

    #[component]
    fn HeightStretchSpecimen() -> impl IntoElement {
        view().flex_row().h(px(200.0)).child(fluent_viewbox(
            ViewboxSettings::new(),
            view().label("art").w(px(100.0)).h(px(100.0)),
        ))
    }

    #[component]
    fn GridSlotSpecimen() -> impl IntoElement {
        view()
            .grid()
            .w(px(300.0))
            .h(px(300.0))
            .child(fluent_viewbox(
                ViewboxSettings::new(),
                view().label("art").w(px(400.0)).h(px(100.0)),
            ))
    }

    #[test]
    fn one_constrained_axis_copies_its_scale_and_stretched_slots_are_fitted() {
        // A flex-column parent stretches width; height stays auto and follows
        // the scaled natural height: 100 × 50 -> 300 × 150 (scale 3).
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<WidthStretchSpecimen>(|| ()));
        settle(&mut core, &mut tree);
        let root = tree.root_of("art");
        assert_rect(
            &tree,
            root,
            (0.0, 0.0, 300.0, 150.0),
            "width-stretched root",
        );
        assert_eq!(stage_scale(&tree, tree.stage_of("art")), (3.0, 3.0));
        assert_rect(
            &tree,
            tree.sizer_of(root),
            (0.0, 0.0, 100.0, 150.0),
            "width-stretched sizer",
        );
        assert!(!tree.animated);

        // A narrow slot clamps UpOnly back to 1: natural 100 × 50 in a
        // 50 × 50 explicit box with Uniform + UpOnly stays 100 × 50, clipped
        // at the top-left, not shrunk to 50 × 25.
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<UpOnlySmallBoxSpecimen>(|| ()));
        settle(&mut core, &mut tree);
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 50.0, 50.0), "up-only root");
        assert_eq!(stage_scale(&tree, stage), (1.0, 1.0));
        assert_rect(&tree, stage, (0.0, 0.0, 100.0, 50.0), "up-only stage");
        assert_rect(
            &tree,
            tree.sizer_of(root),
            (0.0, 0.0, 100.0, 50.0),
            "up-only sizer",
        );

        // Explicit Width with auto height: same fit along the constrained
        // width and auto height.
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<WidthExplicitAutoHeightSpecimen>(|| ()));
        settle(&mut core, &mut tree);
        let root = tree.root_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 300.0, 150.0), "explicit-width root");
        assert_eq!(stage_scale(&tree, tree.stage_of("art")), (3.0, 3.0));

        // A flex-row parent stretches height; width is auto and follows the
        // scaled natural width: 100 × 100 -> 200 × 200 (scale 2).
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<HeightStretchSpecimen>(|| ()));
        settle(&mut core, &mut tree);
        let root = tree.root_of("art");
        assert_rect(
            &tree,
            root,
            (0.0, 0.0, 200.0, 200.0),
            "height-stretched root",
        );
        assert_eq!(stage_scale(&tree, tree.stage_of("art")), (2.0, 2.0));

        // A Grid cell stretches both axes: 400 × 100 in 300 × 300 is
        // Uniform scale 0.75, scaled 300 × 75, centered at y = 112.5.
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GridSlotSpecimen>(|| ()));
        settle(&mut core, &mut tree);
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 300.0, 300.0), "grid-slot root");
        assert_eq!(stage_scale(&tree, stage), (0.75, 0.75));
        assert_rect(
            &tree,
            tree.sizer_of(root),
            (0.0, 0.0, 400.0, 100.0),
            "grid-slot sizer",
        );
        assert_rect(&tree, stage, (0.0, 112.5, 400.0, 100.0), "grid-slot stage");
    }

    #[component]
    fn AutoAndLongTextSpecimen() -> impl IntoElement {
        view()
            .flex_col()
            .items_start()
            .gap(px(12.0))
            .child(view().flex_row().items_start().child(fluent_viewbox(
                ViewboxSettings::new(),
                view().label("auto-art").w(px(100.0)).h(px(50.0)),
            )))
            .child(view().flex_row().items_start().child(fluent_viewbox(
                ViewboxSettings::new(),
                fluent_text_block(
                    "A long wrapping sentence that should not be constrained by the viewbox width",
                    TextBlockSettings::new().wrapping(TextWrapping::Wrap),
                ),
            )))
    }

    #[test]
    fn auto_sized_viewboxes_use_their_natural_size_and_measure_text_unbounded() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<AutoAndLongTextSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let root = tree.root_of("auto-art");
        assert_rect(&tree, root, (0.0, 0.0, 100.0, 50.0), "auto root");
        assert_eq!(stage_scale(&tree, tree.stage_of("auto-art")), (1.0, 1.0));
        assert_rect(
            &tree,
            tree.sizer_of(root),
            (0.0, 0.0, 100.0, 50.0),
            "auto sizer",
        );

        let text = *tree.text_nodes.last().expect("text node");
        let (_, _, width, height) = xywh(&tree.frame_of(text));
        assert!(
            width > 300.0,
            "wrapping text must be measured at its natural width, got {width}"
        );
        assert!(
            height < 40.0,
            "wrapping text must stay on one line, got height {height}"
        );
        // The auto Viewbox follows the text's natural (unscaled) size.
        let text_stage = tree.parent_of(text);
        let text_root = tree.parent_of(text_stage);
        let (_, _, rw, rh) = xywh(&tree.frame_of(text_root));
        assert!(rw > 300.0, "auto Viewbox width follows its text, got {rw}");
        assert!((rh - height).abs() <= 1.0, "height {rh} vs text {height}");
        assert!(!tree.animated);
    }

    #[component]
    fn ReactiveChildSizeSpecimen() -> impl IntoElement {
        let art_width = signal(400.0_f32);
        view()
            .flex_col()
            .items_start()
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view()
                        .label("art")
                        .w(move || px(art_width.get()))
                        .h(px(100.0)),
                )
                .w(px(200.0))
                .h(px(200.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Resize child")
                    .on_press(move || art_width.set(100.0)),
            )
    }

    #[test]
    fn child_natural_size_changes_are_reactive_while_the_slot_stays_fixed() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ReactiveChildSizeSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let stage = tree.stage_of("art");
        assert_rect(&tree, stage, (0.0, 75.0, 400.0, 100.0), "initial stage");
        assert_eq!(stage_scale(&tree, stage), (0.5, 0.5));

        press(&mut core, &mut tree, "Resize child");
        let stage = tree.stage_of("art");
        // 100 × 100 natural in 200 × 200: Uniform scale 2, fills the box.
        assert_rect(&tree, stage, (0.0, 0.0, 100.0, 100.0), "resized stage");
        assert_eq!(stage_scale(&tree, stage), (2.0, 2.0));
        assert_rect(
            &tree,
            tree.sizer_of(tree.root_of("art")),
            (0.0, 0.0, 100.0, 100.0),
            "resized sizer",
        );
        assert!(
            !tree.animated,
            "a child natural-size change must not animate"
        );
    }

    #[component]
    fn EmptySpecimen() -> impl IntoElement {
        view().label("host").w(px(100.0)).h(px(100.0)).child(
            fluent_viewbox_empty(ViewboxSettings::new())
                .w(px(100.0))
                .h(px(100.0)),
        )
    }

    #[test]
    fn empty_viewbox_is_safe_and_reports_zero_scaled_size() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<EmptySpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let host = tree.id("host");
        let root = tree.children[&host][0];
        assert_rect(&tree, root, (0.0, 0.0, 100.0, 100.0), "empty root");
        let sizer = tree.sizer_of(root);
        assert_rect(&tree, sizer, (0.0, 0.0, 0.0, 0.0), "empty sizer");
        let stage = tree.children[&root]
            .iter()
            .copied()
            .find(|id| *id != sizer)
            .expect("stage");
        assert_eq!(stage_scale(&tree, stage), (0.0, 0.0));
        assert!(!tree.animated);
    }

    #[component]
    fn RtlSpecimen() -> impl IntoElement {
        view()
            .direction(LayoutDirection::Rtl)
            .w(px(300.0))
            .h(px(300.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view().label("art").w(px(100.0)).h(px(50.0)),
                )
                .w(px(200.0))
                .h(px(200.0)),
            )
    }

    #[test]
    fn alignment_offsets_stay_physical_in_rtl_layout() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<RtlSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let stage = tree.stage_of("art");
        // 100 × 50 natural in 200 × 200: scale 2, scaled 200 × 100,
        // centered vertically at y = 50 regardless of text direction.
        assert_eq!(stage_scale(&tree, stage), (2.0, 2.0));
        assert_rect(&tree, stage, (0.0, 50.0, 100.0, 50.0), "RTL stage");
    }

    #[component]
    fn ResizingBoxSpecimen() -> impl IntoElement {
        let side = signal(200.0_f64);
        view()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view().label("art").w(px(100.0)).h(px(50.0)),
                )
                .w(move || px(side.get() as f32))
                .h(move || px(side.get() as f32)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Resize box")
                    .on_press(move || side.set(20.0)),
            )
    }

    #[test]
    fn resizing_the_slot_does_not_oscillate() {
        // The Gallery sample drives Width/Height from a slider; every step
        // changes the explicit box. The viewbox must settle on the box size
        // with the matching scale and never bounce between two states.
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ResizingBoxSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let root = tree.root_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 200.0), "initial box");
        assert_eq!(stage_scale(&tree, tree.stage_of("art")), (2.0, 2.0));

        // Resize to a small box: Uniform scale 0.2, scaled 20 × 10.
        press(&mut core, &mut tree, "Resize box");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 20.0, 20.0), "resized box");
        assert_eq!(stage_scale(&tree, stage), (0.2, 0.2));
        assert_rect(&tree, stage, (0.0, 5.0, 100.0, 50.0), "resized stage");
        assert_rect(
            &tree,
            tree.sizer_of(root),
            (0.0, 0.0, 100.0, 50.0),
            "resized sizer",
        );
        // Extra settle passes must leave the same settled layout (no
        // ping-pong between two candidate states).
        for _ in 0..4 {
            let mut events = Vec::new();
            core.take_events(&mut events);
            while let Some(batch) = core.commit() {
                tree.apply(&batch.items);
            }
        }
        let root = tree.root_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 20.0, 20.0), "stable box");
        assert_eq!(stage_scale(&tree, tree.stage_of("art")), (0.2, 0.2));
    }

    const SLICES_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 90 90"><rect width="90" height="90" fill="#f4f4f4"/><circle cx="45" cy="45" r="34" fill="#ffb347"/></svg>"##;

    /// The Gallery sample's content: a 15 DIP bordered Border around a column
    /// with four 40 × 10 colour rectangles, a 90 × 90 image and a caption.
    fn gallery_content() -> impl Element + Styled {
        fluent_border(
            BorderSettings::new()
                .border_brush(AdaptiveColor::rgb(0x808080, 0x808080))
                .border_thickness_all(15.0_f32),
            view()
                .flex_col()
                .bg(AdaptiveColor::rgb(0xA9A9A9, 0xA9A9A9))
                .child(
                    view()
                        .flex_row()
                        .child(
                            view()
                                .label("blue")
                                .w(px(40.0))
                                .h(px(10.0))
                                .bg(AdaptiveColor::rgb(0x0000FF, 0x0000FF)),
                        )
                        .child(
                            view()
                                .label("green")
                                .w(px(40.0))
                                .h(px(10.0))
                                .bg(AdaptiveColor::rgb(0x008000, 0x008000)),
                        )
                        .child(
                            view()
                                .label("red")
                                .w(px(40.0))
                                .h(px(10.0))
                                .bg(AdaptiveColor::rgb(0xFF0000, 0xFF0000)),
                        )
                        .child(
                            view()
                                .label("yellow")
                                .w(px(40.0))
                                .h(px(10.0))
                                .bg(AdaptiveColor::rgb(0xFFFF00, 0xFFFF00)),
                        ),
                )
                .child(
                    image(ImageSrc::svg_markup(SLICES_SVG))
                        .label("Slices image")
                        .w(px(90.0))
                        .h(px(90.0)),
                )
                .child(
                    fluent_text_block(
                        "This is text.",
                        TextBlockSettings::new().alignment(TextAlignment::Center),
                    )
                    .w_full(),
                ),
        )
    }

    #[component]
    fn GalleryContentSpecimen() -> impl IntoElement {
        let side = signal(200.0_f64);
        view()
            .flex_row()
            .items_start()
            .child(
                fluent_viewbox(ViewboxSettings::new(), gallery_content())
                    .w(move || px(side.get() as f32))
                    .h(move || px(side.get() as f32))
                    .self_start(),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Step")
                    .on_press(move || side.update(|v| *v -= 10.0)),
            )
    }

    #[component]
    fn GalleryMaxWidthSpecimen() -> impl IntoElement {
        let max_width = signal(150.0_f32);
        view()
            .flex_row()
            .items_start()
            .child(
                fluent_viewbox(ViewboxSettings::new(), gallery_content())
                    .max_w(move || px(max_width.get()))
                    .self_start(),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Toggle max width")
                    .on_press(move || {
                        max_width.update(|v| *v = if *v > 200.0 { 150.0 } else { 300.0 })
                    }),
            )
    }

    /// Walks up from a labelled descendant to the Viewbox root: the parent
    /// whose children are the transparent sizer and the stage.
    fn viewbox_root_of(tree: &Tree, label: &str) -> u32 {
        let mut node = tree.id(label);
        loop {
            let parent = tree.parent_of(node);
            if let Some(children) = tree.children.get(&parent)
                && children.iter().any(|id| tree.style_of(*id).opacity == 0.0)
            {
                return parent;
            }
            node = parent;
        }
    }

    fn stage_of_root(tree: &Tree, root: u32) -> u32 {
        let sizer = tree.sizer_of(root);
        tree.children[&root]
            .iter()
            .copied()
            .find(|id| *id != sizer)
            .expect("stage is the root's other child")
    }

    fn resize_gallery_at_pixel_ratio(ratio: f32) {
        let mut core = test_core();
        core.set_environment(nsh_core::element::Environment {
            pixel_ratio: ratio,
            ..Default::default()
        });
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GalleryContentSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let root = viewbox_root_of(&tree, "blue");
        let stage = stage_of_root(&tree, root);
        let natural = tree.frame_of(stage).size;
        let text_heights = |tree: &Tree| {
            let mut ids = tree.text_nodes.clone();
            ids.sort_unstable();
            ids.dedup();
            ids.into_iter()
                .map(|id| tree.frame_of(id).size.height.0)
                .collect::<Vec<_>>()
        };
        let initial_text_heights = text_heights(&tree);
        assert_eq!(initial_text_heights.len(), 1, "one caption");
        assert!(!tree.animated, "Viewbox must not emit animation items");

        // The Gallery slider drives Width and Height from 200 down to 20 in
        // steps of 10. Every step must settle in one commit without running
        // the virtual-round budget (the pixel-rounding feedback loop ran 72+
        // layouts and dozens of mount items per step), keep the natural size
        // and text height constant, and land on the matching scale.
        for step in 0..18 {
            let side = 190.0 - 10.0 * step as f32;
            let id = tree.id("Step");
            assert!(core.component_event(id, EventKind::Press, &EventPayload::None));
            let before = core.work_counts();
            let mut batches = 0;
            loop {
                let mut events = Vec::new();
                core.take_events(&mut events);
                let Some(batch) = core.commit() else {
                    break;
                };
                batches += 1;
                tree.apply(&batch.items);
            }
            let after = core.work_counts();
            assert_eq!(
                batches, 1,
                "step {step} (side {side}) must settle in one commit batch"
            );
            assert!(
                after.layouts - before.layouts <= 32,
                "step {step} (side {side}) ran {} layouts; a pixel-rounding feedback loop would run the full virtual-round budget",
                after.layouts - before.layouts
            );
            assert!(
                after.mount_items - before.mount_items <= 12,
                "step {step} (side {side}) emitted {} mount items",
                after.mount_items - before.mount_items
            );
            assert!(
                core.commit().is_none(),
                "step {step} (side {side}) left a pending commit"
            );

            let root = viewbox_root_of(&tree, "blue");
            let stage = stage_of_root(&tree, root);
            let root_frame = xywh(&tree.frame_of(root));
            assert!(
                (root_frame.2 - side).abs() <= 1.0 && (root_frame.3 - side).abs() <= 1.0,
                "step {step}: slot {root_frame:?} vs side {side}"
            );
            // The stage's layout frame is the natural size; layout rounding
            // must not make it move from step to step.
            let stage_size = tree.frame_of(stage).size;
            assert!(
                (stage_size.width.0 - natural.width.0).abs() <= 0.01
                    && (stage_size.height.0 - natural.height.0).abs() <= 0.01,
                "step {step}: natural size moved to {:?} from {natural:?}",
                stage_size
            );
            let heights = text_heights(&tree);
            assert!(
                heights
                    .iter()
                    .all(|height| (height - initial_text_heights[0]).abs() <= 0.01),
                "step {step}: caption height flipped to {heights:?} from {initial_text_heights:?}"
            );

            let (sx, sy) = stage_scale(&tree, stage);
            let expected_scale = root_frame.2 / natural.width.0;
            assert!(
                (sx - expected_scale).abs() <= 0.005 && (sy - expected_scale).abs() <= 0.005,
                "step {step}: scale ({sx}, {sy}) vs expected {expected_scale}"
            );
            let stage_frame = xywh(&tree.frame_of(stage));
            let scaled_height = natural.height.0 * sy;
            let centered_y = (root_frame.3 - scaled_height) / 2.0;
            assert!(
                (stage_frame.1 - centered_y).abs() <= 0.5 / ratio + 0.01,
                "step {step}: offset y {} vs centered {centered_y}",
                stage_frame.1
            );
            assert!(
                stage_frame.0.abs() <= 0.01,
                "step {step}: stage x {} must stay at the left edge",
                stage_frame.0
            );
            let sizer = xywh(&tree.frame_of(tree.sizer_of(root)));
            // Both axes are constrained by the explicit Width/Height box, so
            // the sizer keeps reporting the natural size; the scaled size is
            // carried by the stage transform.
            assert!(
                (sizer.2 - natural.width.0).abs() <= 1.0
                    && (sizer.3 - natural.height.0).abs() <= 1.0,
                "step {step}: sizer {sizer:?} vs natural {natural:?}"
            );
        }
        assert!(!tree.animated, "resizing must not animate");
    }

    #[component]
    fn MaxWidthRelaxSpecimen() -> impl IntoElement {
        let max_width = signal(200.0_f32);
        view()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view().label("art").w(px(400.0)).h(px(100.0)),
                )
                .max_w(move || px(max_width.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Relax")
                    .on_press(move || max_width.set(400.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Tighten")
                    .on_press(move || max_width.set(200.0)),
            )
    }

    #[test]
    fn relaxing_a_size_constraint_restores_the_natural_size() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<MaxWidthRelaxSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 50.0), "constrained root");
        assert_eq!(stage_scale(&tree, stage), (0.5, 0.5));
        assert_rect(&tree, stage, (0.0, 0.0, 400.0, 100.0), "constrained stage");

        press(&mut core, &mut tree, "Relax");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 400.0, 100.0), "relaxed root");
        assert_eq!(stage_scale(&tree, stage), (1.0, 1.0));
        assert_rect(&tree, stage, (0.0, 0.0, 400.0, 100.0), "relaxed stage");

        press(&mut core, &mut tree, "Tighten");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 50.0), "tightened root");
        assert_eq!(stage_scale(&tree, stage), (0.5, 0.5));
        assert!(!tree.animated, "constraint changes must not animate");
    }

    #[component]
    fn MaxHeightRelaxSpecimen() -> impl IntoElement {
        let max_height = signal(50.0_f32);
        view()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view().label("art").w(px(400.0)).h(px(100.0)),
                )
                .max_h(move || px(max_height.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Relax height")
                    .on_press(move || max_height.set(200.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Tighten height")
                    .on_press(move || max_height.set(50.0)),
            )
    }

    #[test]
    fn relaxing_a_height_constraint_restores_the_natural_size() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<MaxHeightRelaxSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 50.0), "constrained root");
        assert_eq!(stage_scale(&tree, stage), (0.5, 0.5));

        press(&mut core, &mut tree, "Relax height");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 400.0, 100.0), "relaxed root");
        assert_eq!(stage_scale(&tree, stage), (1.0, 1.0));
        assert_rect(&tree, stage, (0.0, 0.0, 400.0, 100.0), "relaxed stage");

        press(&mut core, &mut tree, "Tighten height");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 50.0), "tightened root");
        assert_eq!(stage_scale(&tree, stage), (0.5, 0.5));
        assert!(!tree.animated, "constraint changes must not animate");
    }

    #[component]
    fn MinWidthRelaxSpecimen() -> impl IntoElement {
        let min_width = signal(200.0_f32);
        view()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view().label("art").w(px(100.0)).h(px(50.0)),
                )
                .min_w(move || px(min_width.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Relax minimum")
                    .on_press(move || min_width.set(50.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Tighten minimum")
                    .on_press(move || min_width.set(200.0)),
            )
    }

    #[test]
    fn relaxing_a_minimum_size_restores_the_natural_size() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<MinWidthRelaxSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 100.0), "grown root");
        assert_eq!(stage_scale(&tree, stage), (2.0, 2.0));

        press(&mut core, &mut tree, "Relax minimum");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 100.0, 50.0), "natural root");
        assert_eq!(stage_scale(&tree, stage), (1.0, 1.0));
        assert_rect(&tree, stage, (0.0, 0.0, 100.0, 50.0), "natural stage");

        press(&mut core, &mut tree, "Tighten minimum");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 100.0), "grown again");
        assert_eq!(stage_scale(&tree, stage), (2.0, 2.0));
        assert!(!tree.animated, "constraint changes must not animate");
    }

    #[component]
    fn ExactFillSpecimen() -> impl IntoElement {
        let height = signal(200.0_f32);
        view()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view().label("art").w(px(100.0)).h(px(50.0)),
                )
                .w(px(100.0))
                .h(move || px(height.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Resize height")
                    .on_press(move || height.set(100.0)),
            )
    }

    #[test]
    fn an_explicit_axis_equal_to_the_natural_size_does_not_oscillate() {
        // Width equals the natural 100 DIP while height is constrained to
        // 200 DIP. The width axis must stay recognised as constrained, so
        // Uniform keeps scale 1 instead of bouncing between two states.
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<ExactFillSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 100.0, 200.0), "exact-fill root");
        assert_eq!(stage_scale(&tree, stage), (1.0, 1.0));
        assert_rect(&tree, stage, (0.0, 75.0, 100.0, 50.0), "exact-fill stage");
        for _ in 0..4 {
            let mut events = Vec::new();
            core.take_events(&mut events);
            assert!(core.commit().is_none(), "exact-fill layout must be stable");
        }

        press(&mut core, &mut tree, "Resize height");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 100.0, 100.0), "resized root");
        assert_eq!(stage_scale(&tree, stage), (1.0, 1.0));
        assert_rect(&tree, stage, (0.0, 25.0, 100.0, 50.0), "resized stage");
        assert!(!tree.animated, "resizing must not animate");
    }

    fn relax_gallery_max_width_at_pixel_ratio(ratio: f32) {
        let mut core = test_core();
        core.set_environment(nsh_core::element::Environment {
            pixel_ratio: ratio,
            ..Default::default()
        });
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GalleryMaxWidthSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let root = viewbox_root_of(&tree, "blue");
        let stage = stage_of_root(&tree, root);
        let natural = tree.frame_of(stage).size;
        let text_heights = |tree: &Tree| {
            let mut ids = tree.text_nodes.clone();
            ids.sort_unstable();
            ids.dedup();
            ids.into_iter()
                .map(|id| tree.frame_of(id).size.height.0)
                .collect::<Vec<_>>()
        };
        let initial_text_heights = text_heights(&tree);
        assert_eq!(initial_text_heights.len(), 1, "one caption");
        assert!(!tree.animated, "Viewbox must not emit animation items");

        // MaxWidth alternates between 150 and 300 while the height stays
        // auto. Relaxing must grow the slot back to the natural width and
        // restore scale 1 in one commit; tightening must clamp it again.
        for step in 0..6 {
            let relaxed = step % 2 == 0;
            let id = tree.id("Toggle max width");
            assert!(core.component_event(id, EventKind::Press, &EventPayload::None));
            let before = core.work_counts();
            let mut batches = 0;
            loop {
                let mut events = Vec::new();
                core.take_events(&mut events);
                let Some(batch) = core.commit() else {
                    break;
                };
                batches += 1;
                tree.apply(&batch.items);
            }
            let after = core.work_counts();
            assert_eq!(batches, 1, "step {step} must settle in one commit batch");
            // The first toggle settles in 21 layouts (two feedback rounds);
            // the reverse toggle takes one more round as the constrained
            // axis is rediscovered. The pixel-rounding loop would run the
            // full virtual-round budget.
            assert!(
                after.layouts - before.layouts <= 40,
                "step {step} ran {} layouts; a pixel-rounding feedback loop would run the full virtual-round budget",
                after.layouts - before.layouts
            );
            assert!(
                after.mount_items - before.mount_items <= 16,
                "step {step} emitted {} mount items",
                after.mount_items - before.mount_items
            );
            assert!(core.commit().is_none(), "step {step} left a pending commit");

            let root = viewbox_root_of(&tree, "blue");
            let stage = stage_of_root(&tree, root);
            let root_frame = xywh(&tree.frame_of(root));
            let stage_size = tree.frame_of(stage).size;
            assert!(
                (stage_size.width.0 - natural.width.0).abs() <= 0.01
                    && (stage_size.height.0 - natural.height.0).abs() <= 0.01,
                "step {step}: natural size moved to {:?} from {natural:?}",
                stage_size
            );
            let heights = text_heights(&tree);
            assert!(
                heights
                    .iter()
                    .all(|height| (height - initial_text_heights[0]).abs() <= 0.01),
                "step {step}: caption height flipped to {heights:?} from {initial_text_heights:?}"
            );
            let (sx, sy) = stage_scale(&tree, stage);
            let expected_scale = root_frame.2 / natural.width.0;
            assert!(
                (sx - expected_scale).abs() <= 0.005 && (sy - expected_scale).abs() <= 0.005,
                "step {step}: scale ({sx}, {sy}) vs expected {expected_scale}"
            );
            if relaxed {
                assert!(
                    (root_frame.2 - natural.width.0).abs() <= 1.0,
                    "step {step}: relaxed slot width {} vs natural {}",
                    root_frame.2,
                    natural.width.0
                );
                assert!(
                    (sx - 1.0).abs() <= 0.005,
                    "step {step}: relaxed scale {sx} must return to 1"
                );
            } else {
                assert!(
                    (root_frame.2 - 150.0).abs() <= 1.0,
                    "step {step}: tightened slot width {} vs 150",
                    root_frame.2
                );
            }
            let scaled_height = natural.height.0 * sy;
            let centered_y = (root_frame.3 - scaled_height) / 2.0;
            let stage_frame = xywh(&tree.frame_of(stage));
            assert!(
                (stage_frame.1 - centered_y).abs() <= 0.5 / ratio + 0.01,
                "step {step}: offset y {} vs centered {centered_y}",
                stage_frame.1
            );
            let sizer = xywh(&tree.frame_of(tree.sizer_of(root)));
            // Width is constrained by MaxWidth and reports the natural width;
            // height is auto and reports the scaled height.
            assert!(
                (sizer.2 - natural.width.0).abs() <= 1.0 && (sizer.3 - scaled_height).abs() <= 1.0,
                "step {step}: sizer {sizer:?} vs natural width {} and scaled height {scaled_height}",
                natural.width.0
            );
        }
        assert!(!tree.animated, "constraint changes must not animate");
    }

    #[component]
    fn FixedHeightMaxWidth200Specimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_viewbox(
                ViewboxSettings::new(),
                view().label("art").w(px(100.0)).h(px(50.0)),
            )
            .h(px(200.0))
            .max_w(px(200.0)),
        )
    }

    #[component]
    fn FixedHeightMaxWidth400Specimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_viewbox(
                ViewboxSettings::new(),
                view().label("art").w(px(100.0)).h(px(50.0)),
            )
            .h(px(200.0))
            .max_w(px(400.0)),
        )
    }

    #[component]
    fn FixedWidthMaxHeight200Specimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_viewbox(
                ViewboxSettings::new(),
                view().label("art").w(px(50.0)).h(px(100.0)),
            )
            .w(px(200.0))
            .max_h(px(200.0)),
        )
    }

    #[component]
    fn FixedWidthMaxHeight400Specimen() -> impl IntoElement {
        view().flex_col().items_start().child(
            fluent_viewbox(
                ViewboxSettings::new(),
                view().label("art").w(px(50.0)).h(px(100.0)),
            )
            .w(px(200.0))
            .max_h(px(400.0)),
        )
    }

    #[component]
    fn MaxWidthWithFixedHeightSpecimen() -> impl IntoElement {
        let max_width = signal(200.0_f32);
        view()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view().label("art").w(px(100.0)).h(px(50.0)),
                )
                .h(px(200.0))
                .max_w(move || px(max_width.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Relax")
                    .on_press(move || max_width.set(400.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Middle")
                    .on_press(move || max_width.set(300.0)),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Tighten")
                    .on_press(move || max_width.set(200.0)),
            )
    }

    #[test]
    fn fixed_height_with_max_width_scales_uniformly() {
        // Natural 100 x 50 with a fixed height of 200 and a MaxWidth in a
        // shrink-to-fit column: WinUI offers (MaxWidth, 200), so Uniform
        // takes scale 2 at MaxWidth 200 (200 x 100) and scale 4 at 400
        // (400 x 200). The constrained width must not collapse the sizer
        // back to the natural 100 and pin the scale at 1.
        for (max_width, root_size, scale) in [(200.0_f32, 200.0_f32, 2.0_f32), (400.0, 400.0, 4.0)]
        {
            let mut core = test_core();
            let mut tree = Tree::default();
            if max_width == 200.0 {
                core.mount_root(&Root::new::<FixedHeightMaxWidth200Specimen>(|| ()));
            } else {
                core.mount_root(&Root::new::<FixedHeightMaxWidth400Specimen>(|| ()));
            }
            settle(&mut core, &mut tree);
            let root = tree.root_of("art");
            let stage = tree.stage_of("art");
            assert_rect(
                &tree,
                root,
                (0.0, 0.0, root_size, 200.0),
                "fixed-height max-width root",
            );
            assert_eq!(
                stage_scale(&tree, stage),
                (scale, scale),
                "fixed-height max-width {max_width} scale"
            );
            let scaled = (100.0 * scale, 50.0 * scale);
            assert!(
                (scaled.0 - root_size).abs() <= 0.01 && scaled.1 <= 200.0 + 0.01,
                "content {scaled:?} fits {root_size} x 200"
            );
            assert_rect(
                &tree,
                stage,
                (0.0, (200.0 - scaled.1) / 2.0, 100.0, 50.0),
                "fixed-height max-width stage",
            );
            assert!(!tree.animated, "scaling must not animate");
            assert!(
                core.commit().is_none(),
                "fixed-height max-width must settle"
            );
        }
    }

    #[test]
    fn fixed_width_with_max_height_scales_uniformly() {
        // The transposed case: natural 50 x 100, fixed width 200 and a
        // MaxHeight: scale 2 at MaxHeight 200 (100 x 200) and scale 4 at 400
        // (200 x 400).
        for (max_height, root_size, scale) in [(200.0_f32, 200.0_f32, 2.0_f32), (400.0, 400.0, 4.0)]
        {
            let mut core = test_core();
            let mut tree = Tree::default();
            if max_height == 200.0 {
                core.mount_root(&Root::new::<FixedWidthMaxHeight200Specimen>(|| ()));
            } else {
                core.mount_root(&Root::new::<FixedWidthMaxHeight400Specimen>(|| ()));
            }
            settle(&mut core, &mut tree);
            let root = tree.root_of("art");
            let stage = tree.stage_of("art");
            assert_rect(
                &tree,
                root,
                (0.0, 0.0, 200.0, root_size),
                "fixed-width max-height root",
            );
            assert_eq!(
                stage_scale(&tree, stage),
                (scale, scale),
                "fixed-width max-height {max_height} scale"
            );
            assert_rect(
                &tree,
                stage,
                ((200.0 - 50.0 * scale) / 2.0, 0.0, 50.0, 100.0),
                "fixed-width max-height stage",
            );
            assert!(!tree.animated, "scaling must not animate");
            assert!(
                core.commit().is_none(),
                "fixed-width max-height must settle"
            );
        }
    }

    #[test]
    fn relaxing_max_width_with_fixed_height_rescales() {
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<MaxWidthWithFixedHeightSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 200.0), "initial root");
        assert_eq!(stage_scale(&tree, stage), (2.0, 2.0));
        assert_rect(&tree, stage, (0.0, 50.0, 100.0, 50.0), "initial stage");

        press(&mut core, &mut tree, "Relax");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 400.0, 200.0), "relaxed root");
        assert_eq!(stage_scale(&tree, stage), (4.0, 4.0));
        assert_rect(&tree, stage, (0.0, 0.0, 100.0, 50.0), "relaxed stage");

        press(&mut core, &mut tree, "Middle");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 300.0, 200.0), "middle root");
        assert_eq!(stage_scale(&tree, stage), (3.0, 3.0));
        assert_rect(&tree, stage, (0.0, 25.0, 100.0, 50.0), "middle stage");

        press(&mut core, &mut tree, "Tighten");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 200.0), "tightened root");
        assert_eq!(stage_scale(&tree, stage), (2.0, 2.0));
        assert_rect(&tree, stage, (0.0, 50.0, 100.0, 50.0), "tightened stage");
        assert!(!tree.animated, "constraint changes must not animate");
    }

    #[component]
    fn MaxWidthRelaxFrom100Specimen() -> impl IntoElement {
        let max_width = signal(100.0_f32);
        view()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view().label("art").w(px(100.0)).h(px(50.0)),
                )
                .h(px(200.0))
                .max_w(move || px(max_width.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Relax")
                    .on_press(move || max_width.set(400.0)),
            )
    }

    #[component]
    fn MaxWidthRelaxFrom50Specimen() -> impl IntoElement {
        let max_width = signal(50.0_f32);
        view()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view().label("art").w(px(100.0)).h(px(50.0)),
                )
                .h(px(200.0))
                .max_w(move || px(max_width.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Relax")
                    .on_press(move || max_width.set(400.0)),
            )
    }

    #[test]
    fn relaxing_max_width_at_or_below_natural_width_scales_to_fixed_height() {
        // Fixed height 200 wants scale 4 for the natural 100 x 50 child.
        // Starting with MaxWidth at or below the natural width (100 or 50)
        // must not stop the slot from growing to the 400-wide fit target when
        // MaxWidth relaxes to 400.
        for (max_width, initial_slot, initial_scale, initial_y) in [
            (100.0_f32, 100.0_f32, 1.0_f32, 75.0_f32),
            (50.0, 50.0, 0.5, 88.0),
        ] {
            let mut core = test_core();
            let mut tree = Tree::default();
            if max_width == 100.0 {
                core.mount_root(&Root::new::<MaxWidthRelaxFrom100Specimen>(|| ()));
            } else {
                core.mount_root(&Root::new::<MaxWidthRelaxFrom50Specimen>(|| ()));
            }
            settle(&mut core, &mut tree);

            let root = tree.root_of("art");
            let stage = tree.stage_of("art");
            assert_rect(
                &tree,
                root,
                (0.0, 0.0, initial_slot, 200.0),
                "initial constrained root",
            );
            assert_eq!(
                stage_scale(&tree, stage),
                (initial_scale, initial_scale),
                "initial scale at MaxWidth {max_width}"
            );
            assert_rect(
                &tree,
                stage,
                (0.0, initial_y, 100.0, 50.0),
                "initial constrained stage",
            );

            press(&mut core, &mut tree, "Relax");
            let root = tree.root_of("art");
            let stage = tree.stage_of("art");
            assert_rect(&tree, root, (0.0, 0.0, 400.0, 200.0), "relaxed root");
            assert_eq!(
                stage_scale(&tree, stage),
                (4.0, 4.0),
                "relaxed scale after MaxWidth {max_width} -> 400"
            );
            assert_rect(&tree, stage, (0.0, 0.0, 100.0, 50.0), "relaxed stage");
            assert!(!tree.animated, "constraint changes must not animate");
        }
    }

    #[component]
    fn RelaxBothAxesSpecimen() -> impl IntoElement {
        let max_width = signal(200.0_f32);
        let max_height = signal(50.0_f32);
        view()
            .flex_col()
            .items_start()
            .gap(px(8.0))
            .child(
                fluent_viewbox(
                    ViewboxSettings::new(),
                    view().label("art").w(px(400.0)).h(px(100.0)),
                )
                .max_w(move || px(max_width.get()))
                .max_h(move || px(max_height.get())),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Relax both")
                    .on_press(move || {
                        max_width.set(400.0);
                        max_height.set(100.0);
                    }),
            )
            .child(
                nsh_base::button()
                    .accessibility_label("Tighten both")
                    .on_press(move || {
                        max_width.set(200.0);
                        max_height.set(50.0);
                    }),
            )
    }

    #[test]
    fn relaxing_both_maxima_restores_the_natural_size() {
        // Natural 400 x 100 under MaxWidth 200 and MaxHeight 50: both axes
        // are clamped at once and must still grow back to 400 x 100 (scale
        // 1.0) when both maxima relax, instead of locking each fit target to
        // the other axis's shrunk slot (scale 0.5).
        let mut core = test_core();
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<RelaxBothAxesSpecimen>(|| ()));
        settle(&mut core, &mut tree);

        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 50.0), "clamped root");
        assert_eq!(stage_scale(&tree, stage), (0.5, 0.5));
        assert_rect(&tree, stage, (0.0, 0.0, 400.0, 100.0), "clamped stage");

        press(&mut core, &mut tree, "Relax both");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 400.0, 100.0), "relaxed root");
        assert_eq!(stage_scale(&tree, stage), (1.0, 1.0));
        assert_rect(&tree, stage, (0.0, 0.0, 400.0, 100.0), "relaxed stage");

        press(&mut core, &mut tree, "Tighten both");
        let root = tree.root_of("art");
        let stage = tree.stage_of("art");
        assert_rect(&tree, root, (0.0, 0.0, 200.0, 50.0), "tightened root");
        assert_eq!(stage_scale(&tree, stage), (0.5, 0.5));
        assert_rect(&tree, stage, (0.0, 0.0, 400.0, 100.0), "tightened stage");
        assert!(!tree.animated, "constraint changes must not animate");
    }

    #[test]
    fn resizing_gallery_content_settles_without_relayout_feedback() {
        resize_gallery_at_pixel_ratio(1.0);
        resize_gallery_at_pixel_ratio(1.25);
    }

    #[test]
    fn relaxing_gallery_max_width_settles_without_relayout_feedback() {
        relax_gallery_max_width_at_pixel_ratio(1.0);
        relax_gallery_max_width_at_pixel_ratio(1.25);
    }
}
