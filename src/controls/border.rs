//! WinUI's `Border`: a container with a background, a border, rounded corners
//! and padding around one child.
//!
//! `Border` is a visual container, not an interactive control: it has no
//! template, no visual states and no UI Automation peer of its own. Its
//! properties are `Background`, `BackgroundSizing`, `BorderBrush`,
//! `BorderThickness`, `CornerRadius`, `Padding` and the optional
//! `BackgroundTransition`.
//!
//! Layout follows `Border::MeasureOverride` / `ArrangeOverride`: the border and
//! padding are reserved around the child (even when the border brush is
//! transparent), the child is arranged in the remaining rectangle and stretches
//! to it by default, and an empty border measures to the border plus padding.
//! `Border` does not clip its child to its rounded corners in WinUI, and this
//! implementation does not either.
//!
//! Only `Background` animates. Setting `BackgroundTransition` fades the
//! background layer to the new brush over `BrushTransition::Duration` (150 ms
//! by default) with linear RGB interpolation. A fully transparent target, a
//! missing transition, or reduced motion applies immediately. Other properties,
//! including `BorderBrush`, `BorderThickness`, `CornerRadius`, `Padding`,
//! `BackgroundSizing` and the child, change immediately. The details and known
//! differences are in `docs/controls/border.md`.

use nsh_core::prelude::*;

use crate::theme::FluentTheme;

/// WinUI default `BrushTransition.Duration` in milliseconds (`0:0:0.150`).
pub const BRUSH_TRANSITION_DEFAULT_MS: f32 = 150.0;

/// Windows Composition's longest key-frame animation: 24 days, in milliseconds.
const MAX_TRANSITION_MS: f32 = 24.0 * 24.0 * 60.0 * 60.0 * 1000.0;

/// WinUI's `CornerRadius` / `BorderThickness` / `Padding` are non-negative
/// device-independent pixels. Negative, zero and non-finite values are treated
/// as no length for that edge or corner.
fn sanitize_length(length: f32) -> f32 {
    if length.is_finite() && length > 0.0 {
        length
    } else {
        0.0
    }
}

fn sanitize_edges(edges: Edges<f32>) -> Edges<f32> {
    edges.map(|value| sanitize_length(*value))
}

fn sanitize_corners(corners: Corners<f32>) -> Corners<f32> {
    corners.map(|value| sanitize_length(*value))
}

/// NSH snaps border widths in layout with this formula (`Core::used_widths`);
/// the background layer uses the same snapped widths so its edges and radii
/// line up with the native border ring.
fn snap_border(width: f32, ratio: f32) -> f32 {
    if width > 0.0 && ratio.is_finite() && ratio > 0.0 {
        ((width * ratio + 1e-3).floor().max(1.0)) / ratio
    } else {
        width.max(0.0)
    }
}

/// The content edge radii of a box with `corners` inside a border `borders`,
/// matching NSH's inner-corner reduction: each radius loses the wider of the
/// two borders beside it, clamped at zero.
fn inner_corner_radii(corners: Corners<f32>, borders: Edges<f32>) -> Corners<f32> {
    let inner = |radius: f32, a: f32, b: f32| (radius - a.max(b)).max(0.0);
    Corners {
        top_left: inner(corners.top_left, borders.top, borders.left),
        top_right: inner(corners.top_right, borders.top, borders.right),
        bottom_right: inner(corners.bottom_right, borders.bottom, borders.right),
        bottom_left: inner(corners.bottom_left, borders.bottom, borders.left),
    }
}

/// Offsets and corner radii for the absolute background layer, in DIPs
/// relative to the root's padding box (which starts inside the border).
#[derive(Clone, Copy, Debug, PartialEq)]
struct BackgroundGeometry {
    offsets: Edges<f32>,
    radii: Corners<f32>,
}

fn background_geometry(
    sizing: BackgroundSizing,
    corners: Corners<f32>,
    borders: Edges<f32>,
    ratio: f32,
) -> BackgroundGeometry {
    let snapped = borders.map(|width| snap_border(*width, ratio));
    match sizing {
        BackgroundSizing::InnerBorderEdge => BackgroundGeometry {
            offsets: Edges::all(0.0),
            radii: inner_corner_radii(corners, snapped),
        },
        BackgroundSizing::OuterBorderEdge => BackgroundGeometry {
            // The padding box starts inside the border; extend the layer back
            // out to the outer border edge on every side.
            offsets: snapped.map(|width| -*width),
            radii: corners,
        },
    }
}

fn is_clear(color: AdaptiveColor) -> bool {
    color.light.a <= 0.0 && color.dark.a <= 0.0
}

/// The transition that actually runs, in milliseconds, or 0 for an immediate
/// change. Windows clamps `BrushTransition.Duration` to [1 ms, 24 days]; a
/// fully transparent target and reduced motion apply immediately.
fn transition_duration_ms(
    target: AdaptiveColor,
    transition: Option<BrushTransition>,
    reduced_motion: bool,
) -> f32 {
    if reduced_motion || is_clear(target) {
        return 0.0;
    }
    let Some(transition) = transition else {
        return 0.0;
    };
    let duration = transition.duration.get();
    if duration.is_nan() {
        0.0
    } else {
        duration.clamp(1.0, MAX_TRANSITION_MS)
    }
}

/// WinUI `BackgroundSizing`: how the background reaches the border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackgroundSizing {
    /// The background ends at the inner edge of the border (WinUI's default).
    #[default]
    InnerBorderEdge,
    /// The background extends under the border to its outer edge.
    OuterBorderEdge,
}

/// WinUI `BrushTransition`: animates changes of `Border.Background`.
///
/// The transition is enabled by assigning `Some(BrushTransition::new())` to
/// [`BorderSettings::background_transition`]. Its default duration is
/// [`BRUSH_TRANSITION_DEFAULT_MS`] (150 ms) with linear RGB interpolation.
///
/// NSH represents brushes as [`AdaptiveColor`]s, so every change of the
/// `background` value is a new brush and animates while a transition is set.
/// A color that is fully transparent in both appearances is treated as WinUI's
/// `null` brush: setting it clears the background immediately.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrushTransition {
    /// `Duration` in milliseconds. Values are clamped to Windows
    /// Composition's 1 ms to 24-day range; `NaN` disables the transition for
    /// that value, and non-positive values become 1 ms. Reactive.
    pub duration: Prop<f32>,
}

impl Default for BrushTransition {
    fn default() -> Self {
        Self {
            duration: Prop::from(BRUSH_TRANSITION_DEFAULT_MS),
        }
    }
}

impl BrushTransition {
    /// WinUI's default: 150 ms.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Duration` in milliseconds; see [`Self::duration`] for the range.
    pub fn duration(mut self, duration: impl Into<Prop<f32>>) -> Self {
        self.duration = duration.into();
        self
    }
}

/// WinUI `Border`'s properties.
///
/// Every field is a [`Prop`] and may follow app state. Defaults are WinUI's:
/// no background, no border brush, zero thickness / corner radius / padding,
/// `BackgroundSizing::InnerBorderEdge`, and no background transition.
#[derive(Clone, Copy, Debug)]
pub struct BorderSettings {
    /// `Background`: the brush filling the background layer. The fully
    /// transparent default means no brush. Only this property animates.
    pub background: Prop<AdaptiveColor>,
    /// `BackgroundSizing`: whether the background ends at the inner border
    /// edge (default) or extends under the border to the outer edge.
    pub background_sizing: Prop<BackgroundSizing>,
    /// `BorderBrush`: the color of the border ring.
    pub border_brush: Prop<AdaptiveColor>,
    /// `BorderThickness` in DIPs, `[top, right, bottom, left]`. Reserves layout
    /// space even when `border_brush` is transparent.
    pub border_thickness: Prop<Edges<f32>>,
    /// `CornerRadius` in DIPs, clockwise
    /// `[top_left, top_right, bottom_right, bottom_left]`.
    pub corner_radius: Prop<Corners<f32>>,
    /// `Padding` in DIPs, `[top, right, bottom, left]`, between the border and
    /// the child.
    pub padding: Prop<Edges<f32>>,
    /// `BackgroundTransition`: animates changes of `background`. `None`
    /// (WinUI's default) or reduced motion applies background changes
    /// immediately.
    pub background_transition: Prop<Option<BrushTransition>>,
}

impl Default for BorderSettings {
    fn default() -> Self {
        Self {
            background: Prop::from(AdaptiveColor::TRANSPARENT),
            background_sizing: Prop::from(BackgroundSizing::InnerBorderEdge),
            border_brush: Prop::from(AdaptiveColor::TRANSPARENT),
            border_thickness: Prop::from(Edges::all(0.0_f32)),
            corner_radius: Prop::from(Corners::all(0.0_f32)),
            padding: Prop::from(Edges::all(0.0_f32)),
            background_transition: Prop::from(None),
        }
    }
}

impl BorderSettings {
    /// WinUI's defaults: no brushes, zero thickness / corners / padding,
    /// inner-edge background sizing and no background transition.
    pub fn new() -> Self {
        Self::default()
    }

    /// `Background`.
    pub fn background(mut self, background: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.background = background.into();
        self
    }

    /// `BackgroundSizing`.
    pub fn background_sizing(mut self, sizing: impl Into<Prop<BackgroundSizing>>) -> Self {
        self.background_sizing = sizing.into();
        self
    }

    /// `BorderBrush`.
    pub fn border_brush(mut self, brush: impl Into<Prop<AdaptiveColor>>) -> Self {
        self.border_brush = brush.into();
        self
    }

    /// `BorderThickness` in DIPs, with top, right, bottom and left edges
    /// (`Edges::from([top, right, bottom, left])` or `Edges::all(..)`).
    pub fn border_thickness(mut self, thickness: impl Into<Prop<Edges<f32>>>) -> Self {
        self.border_thickness = thickness.into();
        self
    }

    /// `BorderThickness` on every edge in DIPs.
    pub fn border_thickness_all(mut self, thickness: impl Into<Prop<f32>>) -> Self {
        let thickness = thickness.into();
        self.border_thickness = Prop::bind(move || Edges::all(thickness.get()));
        self
    }

    /// `CornerRadius` in DIPs, clockwise from the top left
    /// (`Corners::from([top_left, top_right, bottom_right, bottom_left])` or
    /// `Corners::all(..)`).
    pub fn corner_radius(mut self, radius: impl Into<Prop<Corners<f32>>>) -> Self {
        self.corner_radius = radius.into();
        self
    }

    /// `CornerRadius` on every corner in DIPs.
    pub fn corner_radius_all(mut self, radius: impl Into<Prop<f32>>) -> Self {
        let radius = radius.into();
        self.corner_radius = Prop::bind(move || Corners::all(radius.get()));
        self
    }

    /// `Padding` in DIPs, with top, right, bottom and left edges
    /// (`Edges::from([top, right, bottom, left])` or `Edges::all(..)`).
    pub fn padding(mut self, padding: impl Into<Prop<Edges<f32>>>) -> Self {
        self.padding = padding.into();
        self
    }

    /// `Padding` on every edge in DIPs.
    pub fn padding_all(mut self, padding: impl Into<Prop<f32>>) -> Self {
        let padding = padding.into();
        self.padding = Prop::bind(move || Edges::all(padding.get()));
        self
    }

    /// `BackgroundTransition`; `Some(BrushTransition::new())` enables the
    /// default 150 ms linear fade of `background` changes.
    pub fn background_transition(
        mut self,
        transition: impl Into<Prop<Option<BrushTransition>>>,
    ) -> Self {
        self.background_transition = transition.into();
        self
    }
}

/// The `Background` layer: an absolutely positioned view behind the child.
/// It carries the color transition; the root carries the border ring, radii
/// and padding, and never clips the child (matching WinUI's `Border`).
fn background_layer(settings: BorderSettings, theme: FluentTheme) -> impl Element + Styled {
    let BorderSettings {
        background,
        background_sizing,
        border_thickness,
        corner_radius,
        background_transition,
        ..
    } = settings;
    let geometry = move || {
        background_geometry(
            background_sizing.get(),
            sanitize_corners(corner_radius.get()),
            sanitize_edges(border_thickness.get()),
            pixel_ratio(),
        )
    };
    view()
        .absolute()
        .top(move || px(geometry().offsets.top))
        .right(move || px(geometry().offsets.right))
        .bottom(move || px(geometry().offsets.bottom))
        .left(move || px(geometry().offsets.left))
        .rounded_tl(move || px(geometry().radii.top_left))
        .rounded_tr(move || px(geometry().radii.top_right))
        .rounded_br(move || px(geometry().radii.bottom_right))
        .rounded_bl(move || px(geometry().radii.bottom_left))
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .bg(move || background.get())
        .transition_colors()
        .duration(move || {
            transition_duration_ms(
                background.get(),
                background_transition.get(),
                theme.reduced_motion(),
            )
        })
        .ease_linear()
}

fn border_shell(settings: BorderSettings, child: Option<AnyElement>) -> impl Element + Styled {
    let theme = FluentTheme::current();
    let BorderSettings {
        border_brush,
        border_thickness,
        corner_radius,
        padding,
        ..
    } = settings;
    let mut root = view()
        .grid()
        .relative()
        .border_color(move || border_brush.get())
        .border_t(move || px(sanitize_edges(border_thickness.get()).top))
        .border_r(move || px(sanitize_edges(border_thickness.get()).right))
        .border_b(move || px(sanitize_edges(border_thickness.get()).bottom))
        .border_l(move || px(sanitize_edges(border_thickness.get()).left))
        .rounded_tl(move || px(sanitize_corners(corner_radius.get()).top_left))
        .rounded_tr(move || px(sanitize_corners(corner_radius.get()).top_right))
        .rounded_br(move || px(sanitize_corners(corner_radius.get()).bottom_right))
        .rounded_bl(move || px(sanitize_corners(corner_radius.get()).bottom_left))
        .pt(move || px(sanitize_edges(padding.get()).top))
        .pr(move || px(sanitize_edges(padding.get()).right))
        .pb(move || px(sanitize_edges(padding.get()).bottom))
        .pl(move || px(sanitize_edges(padding.get()).left))
        .child(background_layer(settings, theme));
    if let Some(child) = child {
        root = root.child(child);
    }
    root
}

/// WinUI `Border` with one child.
///
/// The child is laid out inside the border and padding and stretches to the
/// remaining area by default. It is not clipped to the rounded corners, as in
/// WinUI. An empty border uses [`fluent_border_empty`].
///
/// ```
/// use fluent_nsh::controls::{BorderSettings, fluent_border};
/// use nsh_core::prelude::*;
/// # let runtime = nsh_core::element::Runtime::default();
/// # let _entered = runtime.enter();
///
/// let card = fluent_border(
///     BorderSettings::new()
///         .background(AdaptiveColor::rgb(0xffffffff, 0xff2b2b2b))
///         .border_brush(AdaptiveColor::rgb(0xffd700, 0xffd700))
///         .border_thickness_all(2.0)
///         .corner_radius_all(8.0)
///         .padding_all(12.0),
///     text("Text inside a border"),
/// );
/// ```
pub fn fluent_border(settings: BorderSettings, child: impl IntoElement) -> impl Element + Styled {
    border_shell(settings, Some(child.into_element()))
}

/// WinUI `Border` with no child.
///
/// Without a child the border measures to its border thickness plus padding,
/// matching WinUI's `Border::MeasureOverride`.
pub fn fluent_border_empty(settings: BorderSettings) -> impl Element + Styled {
    border_shell(settings, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::{
        ApproxTextEngine, Color, Core, MountBatch, MountItem, Points, Size, TransitionProps,
        ViewStyle,
        element::{Root, Runtime},
    };

    fn with_runtime(f: impl FnOnce()) {
        let runtime = Runtime::default();
        let _entered = runtime.enter();
        f();
    }

    #[test]
    fn defaults_follow_winui() {
        with_runtime(|| {
            let settings = BorderSettings::default();
            assert_eq!(settings.background.get(), AdaptiveColor::TRANSPARENT);
            assert_eq!(
                settings.background_sizing.get(),
                BackgroundSizing::InnerBorderEdge
            );
            assert_eq!(settings.border_brush.get(), AdaptiveColor::TRANSPARENT);
            assert_eq!(settings.border_thickness.get(), Edges::all(0.0));
            assert_eq!(settings.corner_radius.get(), Corners::all(0.0));
            assert_eq!(settings.padding.get(), Edges::all(0.0));
            assert_eq!(settings.background_transition.get(), None);
            let transition = BrushTransition::default();
            assert_eq!(transition.duration.get(), BRUSH_TRANSITION_DEFAULT_MS);
            assert_eq!(BRUSH_TRANSITION_DEFAULT_MS, 150.0);
        });
    }

    #[test]
    fn builders_override_each_property() {
        with_runtime(|| {
            let background = AdaptiveColor::rgb(0x336699, 0x224466);
            let brush = AdaptiveColor::rgb(0x112233, 0x445566);
            let transition = BrushTransition::new().duration(300.0);
            let settings = BorderSettings::new()
                .background(background)
                .background_sizing(BackgroundSizing::OuterBorderEdge)
                .border_brush(brush)
                .border_thickness(Edges::from([1.0, 2.0, 3.0, 4.0]))
                .corner_radius(Corners::from([5.0, 6.0, 7.0, 8.0]))
                .padding(Edges::from([9.0, 10.0, 11.0, 12.0]))
                .background_transition(Some(transition));
            assert_eq!(settings.background.get(), background);
            assert_eq!(
                settings.background_sizing.get(),
                BackgroundSizing::OuterBorderEdge
            );
            assert_eq!(settings.border_brush.get(), brush);
            assert_eq!(
                settings.border_thickness.get(),
                Edges {
                    top: 1.0,
                    right: 2.0,
                    bottom: 3.0,
                    left: 4.0
                }
            );
            assert_eq!(
                settings.corner_radius.get(),
                Corners {
                    top_left: 5.0,
                    top_right: 6.0,
                    bottom_right: 7.0,
                    bottom_left: 8.0
                }
            );
            assert_eq!(
                settings.padding.get(),
                Edges {
                    top: 9.0,
                    right: 10.0,
                    bottom: 11.0,
                    left: 12.0
                }
            );
            let bound = settings.background_transition.get().unwrap();
            assert_eq!(bound.duration.get(), 300.0);

            let uniform = BorderSettings::new()
                .border_thickness_all(2.0)
                .corner_radius_all(8.0)
                .padding_all(12.0)
                .padding_all(4.0);
            assert_eq!(uniform.border_thickness.get(), Edges::all(2.0));
            assert_eq!(uniform.corner_radius.get(), Corners::all(8.0));
            assert_eq!(uniform.padding.get(), Edges::all(4.0));
        });
    }

    #[test]
    fn invalid_geometry_is_treated_as_zero() {
        assert_eq!(sanitize_length(-1.0), 0.0);
        assert_eq!(sanitize_length(0.0), 0.0);
        assert_eq!(sanitize_length(f32::NAN), 0.0);
        assert_eq!(sanitize_length(f32::INFINITY), 0.0);
        assert_eq!(sanitize_length(f32::NEG_INFINITY), 0.0);
        assert_eq!(sanitize_length(2.5), 2.5);
        assert_eq!(
            sanitize_edges(Edges {
                top: -2.0,
                right: f32::NAN,
                bottom: 0.0,
                left: 3.0
            }),
            Edges {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: 3.0
            }
        );
        assert_eq!(
            sanitize_corners(Corners {
                top_left: 4.0,
                top_right: -1.0,
                bottom_right: f32::INFINITY,
                bottom_left: f32::NAN
            }),
            Corners {
                top_left: 4.0,
                top_right: 0.0,
                bottom_right: 0.0,
                bottom_left: 0.0
            }
        );
    }

    #[test]
    fn border_snapping_matches_nsh_layout() {
        assert_eq!(snap_border(1.0, 1.0), 1.0);
        assert_eq!(snap_border(1.0, 1.25), 0.8);
        assert_eq!(snap_border(2.0, 1.25), 1.6);
        assert_eq!(snap_border(1.0, 1.5), 1.0 / 1.5);
        assert_eq!(snap_border(2.0, 1.5), 2.0);
        assert_eq!(snap_border(3.0, 2.0), 3.0);
        assert_eq!(snap_border(0.0, 1.5), 0.0);
        assert_eq!(snap_border(1.0, 0.0), 1.0);
        assert_eq!(snap_border(1.0, f32::NAN), 1.0);
        assert_eq!(snap_border(1.0, f32::INFINITY), 1.0);
    }

    #[test]
    fn inner_corner_radii_subtract_the_wider_adjacent_border() {
        let corners = Corners {
            top_left: 12.0,
            top_right: 8.0,
            bottom_right: 4.0,
            bottom_left: 2.0,
        };
        let borders = Edges {
            top: 2.0,
            right: 4.0,
            bottom: 6.0,
            left: 8.0,
        };
        assert_eq!(
            inner_corner_radii(corners, borders),
            Corners {
                top_left: 4.0,
                top_right: 4.0,
                bottom_right: 0.0,
                bottom_left: 0.0
            }
        );
        assert_eq!(
            inner_corner_radii(Corners::all(5.0), Edges::all(2.0)),
            Corners::all(3.0)
        );
        assert_eq!(
            inner_corner_radii(Corners::all(5.0), Edges::all(8.0)),
            Corners::all(0.0)
        );
    }

    #[test]
    fn background_sizing_chooses_offset_and_radii() {
        let corners = Corners {
            top_left: 12.0,
            top_right: 8.0,
            bottom_right: 4.0,
            bottom_left: 2.0,
        };
        let borders = Edges {
            top: 2.0,
            right: 4.0,
            bottom: 6.0,
            left: 8.0,
        };
        let inner = background_geometry(BackgroundSizing::InnerBorderEdge, corners, borders, 1.0);
        assert_eq!(inner.offsets, Edges::all(0.0));
        assert_eq!(
            inner.radii,
            Corners {
                top_left: 4.0,
                top_right: 4.0,
                bottom_right: 0.0,
                bottom_left: 0.0
            }
        );
        let outer = background_geometry(BackgroundSizing::OuterBorderEdge, corners, borders, 1.0);
        assert_eq!(
            outer.offsets,
            Edges {
                top: -2.0,
                right: -4.0,
                bottom: -6.0,
                left: -8.0
            }
        );
        assert_eq!(outer.radii, corners);

        // The layer's inner corners follow the snapped border widths, and the
        // outer layer offsets by the same snapped widths.
        let snapped = background_geometry(
            BackgroundSizing::InnerBorderEdge,
            Corners::all(10.0),
            Edges::all(1.0),
            1.5,
        );
        let one_pixel = 1.0 / 1.5;
        assert_eq!(snapped.offsets, Edges::all(0.0));
        assert_eq!(snapped.radii, Corners::all(10.0 - one_pixel));
        let outer_snapped = background_geometry(
            BackgroundSizing::OuterBorderEdge,
            Corners::all(10.0),
            Edges::all(1.0),
            1.5,
        );
        assert_eq!(outer_snapped.offsets, Edges::all(-one_pixel));
        assert_eq!(outer_snapped.radii, Corners::all(10.0));
    }

    #[test]
    fn transition_duration_follows_brush_transition() {
        with_runtime(|| {
            let color = AdaptiveColor::rgb(0x336699, 0x336699);
            let transition = Some(BrushTransition::new());
            assert_eq!(transition_duration_ms(color, transition, false), 150.0);
            assert_eq!(transition_duration_ms(color, None, false), 0.0);
            assert_eq!(transition_duration_ms(color, transition, true), 0.0);
            assert_eq!(
                transition_duration_ms(AdaptiveColor::TRANSPARENT, transition, false),
                0.0
            );
            // Transparent in only one appearance is still a brush and animates.
            let adaptive = AdaptiveColor::new(Hsla::transparent_black(), Hsla::black());
            assert_eq!(transition_duration_ms(adaptive, transition, false), 150.0);

            let with_duration = |duration: f32| Some(BrushTransition::new().duration(duration));
            assert_eq!(
                transition_duration_ms(color, with_duration(0.0), false),
                1.0
            );
            assert_eq!(
                transition_duration_ms(color, with_duration(-5.0), false),
                1.0
            );
            assert_eq!(
                transition_duration_ms(color, with_duration(300.0), false),
                300.0
            );
            assert_eq!(
                transition_duration_ms(color, with_duration(f32::NAN), false),
                0.0
            );
            assert_eq!(
                transition_duration_ms(color, with_duration(f32::INFINITY), false),
                MAX_TRANSITION_MS
            );
            assert_eq!(
                transition_duration_ms(color, with_duration(f32::NEG_INFINITY), false),
                1.0
            );
            assert_eq!(
                transition_duration_ms(color, with_duration(MAX_TRANSITION_MS * 2.0), false),
                MAX_TRANSITION_MS
            );
        });
    }

    #[component]
    fn MountedBorder() -> impl IntoElement {
        fluent_border(
            BorderSettings::new()
                .background(AdaptiveColor::rgb(0x336699, 0x336699))
                .border_brush(AdaptiveColor::rgb(0xffd700, 0xffd700))
                .border_thickness(Edges::from([2.0, 4.0, 6.0, 8.0]))
                .corner_radius(Corners::from([12.0, 8.0, 4.0, 2.0]))
                .padding(Edges::from([1.0, 2.0, 3.0, 4.0]))
                .background_transition(Some(BrushTransition::new().duration(300.0))),
            text("Inside"),
        )
    }

    fn find_view_style(
        batch: &MountBatch,
        predicate: impl Fn(&ViewStyle) -> bool,
    ) -> (u32, &ViewStyle) {
        batch
            .items
            .iter()
            .find_map(|item| match item {
                MountItem::ViewStyle { id, style } if predicate(style) => Some((*id, &**style)),
                _ => None,
            })
            .expect("matching ViewStyle")
    }

    #[test]
    fn mounted_shell_keeps_child_unclipped_and_transitions_only_background() {
        let mut core = Core::new(
            ApproxTextEngine,
            Size {
                width: Points(400.0),
                height: Points(300.0),
            },
        );
        core.mount_root(&Root::new::<MountedBorder>(|| ()));
        let batch = core.commit().expect("first mount batch");

        let (_, root) = find_view_style(&batch, |style| {
            style.borders.widths.top == Points(2.0) && !style.overflow_hidden
        });
        assert!(
            !root.overflow_hidden,
            "WinUI Border does not clip its child"
        );
        assert_eq!(
            root.borders.widths,
            Edges {
                top: Points(2.0),
                right: Points(4.0),
                bottom: Points(6.0),
                left: Points(8.0)
            }
        );
        assert_eq!(root.corner_radius.top_left, Some(Points(12.0)));
        assert_eq!(root.corner_radius.bottom_left, Some(Points(2.0)));
        assert_eq!(root.transition, None);

        let (_, layer) = find_view_style(&batch, |style| style.transition.is_some());
        let transition = layer.transition.expect("background transition");
        assert_eq!(transition.duration, 300.0);
        assert_eq!(transition.delay, 0.0);
        assert_eq!(transition.easing, [0.0, 0.0, 1.0, 1.0]);
        assert!(transition.properties.has(TransitionProps::COLORS));
        assert!(!transition.properties.has(TransitionProps::SHAPE));
        assert_eq!(
            layer.background_color,
            Color::from(AdaptiveColor::rgb(0x336699, 0x336699).light)
        );
        // InnerBorderEdge: content-edge radii from the border widths.
        assert_eq!(layer.corner_radius.top_left, Some(Points(4.0)));
        assert_eq!(layer.corner_radius.top_right, Some(Points(4.0)));
        assert_eq!(layer.corner_radius.bottom_right, Some(Points(0.0)));
        assert_eq!(layer.corner_radius.bottom_left, Some(Points(0.0)));
    }
}
