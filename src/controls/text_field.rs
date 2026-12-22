//! Shared Box visuals. Callers own the editor's behavior, trailing buttons,
//! accessibility semantics and popup anchor. `joined` flattens the lower
//! corners while a suggestion list touches the field.
use crate::icons::{IconStyle, icon_variant};
use crate::theme::Palette;
use nsh_core::canvas::{CanvasGradient, FillRule};
use nsh_core::element::{CanvasView, Input, Painter, canvas};
use nsh_core::element::{ImageSrc, text as text_label};
use nsh_core::prelude::*;
use std::rc::Rc;

/// `TextControlThemeMinHeight`: the field's height.
pub(super) const FIELD_HEIGHT: f32 = 32.0;
/// `ControlCornerRadius`.
pub(super) const FIELD_RADIUS: f32 = 4.0;
const FIELD_BORDER: f32 = 1.0;
const FOCUSED_FIELD_BORDER: f32 = 2.0;
// The WinUI stroke's outside arc is slightly wider than its nominal radius.
// A half-stroke outset matches the observed cap without changing layout.
const FIELD_OUTER_RADIUS: f32 = FIELD_RADIUS + FIELD_BORDER / 2.0;
/// `TextControlElevationBorderBrush`: the strong bottom stop is reached 1 DIP
/// above the bottom edge and fades to the soft stop 2 DIP above it.
const FIELD_GRADIENT_FADE: f32 = 1.0;
/// `TextControlThemePadding` left.
const TEXT_LEFT_INSET: f32 = 10.0;
pub(super) const FIELD_GROUP: &str = "fluent-text-field";

/// The editor's type styling, as WinUI's `TextBox` exposes it. Every field is
/// an explicit override: `size` replaces the theme's 14 DIP default, and the
/// rest are inert until set.
#[derive(Clone, Copy, Debug)]
pub(super) struct FieldText {
    /// `FontSize`. Reacts by re-laying out the field's single line.
    pub size: Prop<f32>,
    /// `FontFamily`. `None` keeps the shell's inherited family.
    pub family: Option<Prop<SharedString>>,
    /// `FontStyle="Italic"`. Static; `false` also resets an italic ancestor.
    pub italic: bool,
    /// `CharacterSpacing` (1/1000 em). Reactive.
    pub character_spacing: Prop<f64>,
    /// `Foreground`. `None` uses the theme's primary text colour.
    pub foreground: Option<Prop<AdaptiveColor>>,
    /// `SelectionHighlightColor`. `None` keeps the theme's focus accent.
    pub selection: Option<Prop<Hsla>>,
}

impl Default for FieldText {
    fn default() -> Self {
        Self {
            size: Prop::from(14.0_f32),
            family: None,
            italic: false,
            character_spacing: Prop::from(0.0_f64),
            foreground: None,
            selection: None,
        }
    }
}

/// The height of one line of editor text: WinUI's natural single-line
/// `TextBox` height is the font size's line stack (4/3 of the size) plus
/// `TextControlThemePadding` (5 top, 6 bottom) and the 1 DIP border, floored
/// by `TextControlThemeMinHeight`.
pub(super) fn single_line_height(font_size: f32) -> f32 {
    let size = if font_size.is_finite() && font_size > 0.0 {
        font_size
    } else {
        14.0
    };
    (13.0 + size * 4.0 / 3.0).max(FIELD_HEIGHT)
}

/// `CharacterSpacing` (1/1000 em) as DIPs, the same conversion the TextBlock
/// uses. Non-finite values collapse to zero.
fn letter_spacing_dips(character_spacing: f64, font_size: f32) -> f32 {
    if character_spacing.is_finite() {
        (character_spacing / 1000.0 * f64::from(font_size)) as f32
    } else {
        0.0
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn text_field(
    p: Palette,
    input: Input,
    text: impl Fn() -> String + 'static,
    focused: Signal<bool>,
    hovered: Signal<bool>,
    disabled: Prop<bool>,
    right_inset: impl Fn() -> f32 + 'static,
    joined: impl Fn() -> bool + Copy + 'static,
    content_overlay: Option<AnyElement>,
    style: FieldText,
    multiline: bool,
) -> View {
    // Windows RichEdit uses the editor foreground for highlighted text too.
    // Only switch it when no unselected glyphs would change color.
    let selection = signal((0u32, 0u32));
    let font_size = style.size;
    // A caller's `Foreground` is a fixed colour, so it goes into the editor's
    // resolved style rather than a per-frame closure: the native editor
    // repaints from that style whenever it restyles (hover, focus, a width
    // change), and a closure would be replaced by the theme's ink there.
    let custom = style.foreground.map(|foreground| {
        if disabled.get() {
            color(p.disabled_text)
        } else {
            color(foreground.get())
        }
    });
    let input = input
        .on_selection_change(move |s: &nsh_core::element::Selection| {
            selection.set((s.start, s.end))
        })
        .w_full()
        .pl(px(TEXT_LEFT_INSET))
        .pr(move || px(right_inset()))
        .border(px(0.0))
        .bg(AdaptiveColor::TRANSPARENT)
        .text_size(move || px(font_size.get()))
        .placeholder_color(move || {
            if disabled.get() {
                color(p.disabled_text)
            } else {
                color(p.muted)
            }
        })
        .caret_color(move || color(p.ink))
        .selection_color(move || match style.selection {
            Some(selection) => selection.get(),
            None => color(p.focus),
        });
    let input = match custom {
        Some(foreground) => input.text_color(foreground),
        None => input.text_color(move || {
            if disabled.get() {
                p.disabled_text
            } else if focused.get()
                && selection.get().0 == 0
                && selection.get().1 > 0
                && selection.get().1 as usize == text().encode_utf16().count()
            {
                p.on_accent
            } else {
                p.ink
            }
        }),
    };
    // The single-line field centres one line in a fixed height; a multi-line
    // editor grows with its content from the same padding. The editor fills
    // the border's inner box, so its height follows the field height, not the
    // outer template height.
    let input = if multiline {
        input.pt(px(5.0)).pb(px(6.0))
    } else {
        input.h_full()
    };
    let input = if let Some(family) = style.family {
        input.font_family(move || family.get())
    } else {
        input
    };
    // Both styles are set explicitly, matching the TextBlock: NSH's `.italic()`
    // only ever turns slant on, so a Normal field inside an italic ancestor
    // needs the Tailwind `not-italic` reset.
    let input = if style.italic {
        input.italic()
    } else {
        input.app_class(Some("not-italic".into()))
    };
    let input = input.letter_spacing(move || {
        AbsoluteLength::Points(px(letter_spacing_dips(
            style.character_spacing.get(),
            font_size.get(),
        )))
    });
    // The rounded fill and border live on a non-interactive underlay so the
    // focused 2 DIP bottom edge does not move the input or its text.
    let chrome = view()
        .absolute()
        .inset_0()
        .pointer_events(PointerEvents::None)
        .accessibility_elements_hidden(true)
        .rounded(px(FIELD_OUTER_RADIUS))
        .style_when(joined, |s| s.rounded_bl(px(0.0)).rounded_br(px(0.0)))
        .bg(move || {
            if disabled.get() {
                p.control_fill_disabled
            } else if focused.get() {
                p.surface
            } else {
                p.control_fill
            }
        })
        .group_hover_named(FIELD_GROUP, move |style| {
            style.bg(move || {
                if disabled.get() {
                    p.control_fill_disabled
                } else if focused.get() {
                    p.surface
                } else {
                    p.control_fill_hover
                }
            })
        });

    let field = view()
        .relative()
        .flex()
        .flex_row()
        .w_full()
        .style_when(multiline, |field| field.min_h(px(FIELD_HEIGHT)))
        .style_when(!multiline, |field| {
            field.h(move || px(single_line_height(font_size.get())))
        })
        .p(px(FIELD_BORDER))
        .group_named(FIELD_GROUP)
        .on_mouse_enter(move |_: &MouseEvent| hovered.set(true))
        .on_mouse_leave(move |_: &MouseEvent| hovered.set(false))
        .child(chrome)
        .child(input);
    // An optional layer may cover the input's own glyphs, but it must stay
    // beneath the outline so focused edges remain visible. PasswordBox uses
    // this for its opaque plaintext preview over the masked editor.
    let field = match content_overlay {
        Some(overlay) => field.child(overlay),
        None => field,
    };
    field.child(field_outline(p, focused, disabled, joined))
}

/// Fill a single even-odd ring with WinUI's vertical brush. Neither the
/// elevation fade nor the focus accent has a separate corner tile: the same
/// outer arc clips the brush at every height, including its strongest rows.
fn field_outline(
    palette: Palette,
    focused: Signal<bool>,
    disabled: Prop<bool>,
    joined: impl Fn() -> bool + 'static,
) -> CanvasView {
    let extent = signal(size(px(0.0), px(0.0)));
    canvas(move || {
        let extent = extent.get();
        let (w, h) = (extent.width.0, extent.height.0);
        let disabled = disabled.get();
        let focused = focused.get() && !disabled;
        // XAML layout rounding puts the one-DIP border on two device pixels
        // at 150%, rather than blending the second row with the field fill.
        // Snap only the paint insets; the control's layout stays in DIPs.
        let side = round_to_nearest_pixel(px(FIELD_BORDER));
        let bottom = round_to_nearest_pixel(px(if focused {
            FOCUSED_FIELD_BORDER
        } else {
            FIELD_BORDER
        }));
        if w <= 2.0 * side.0 || h <= side.0 + bottom.0 {
            return Painter::new();
        }
        let radius = px(FIELD_OUTER_RADIUS);
        let outer = Bounds::new(point(px(0.0), px(0.0)), extent);
        let inner = Bounds::new(
            point(side, side),
            size(px(w) - side * 2.0, px(h) - bottom - side),
        );
        let top_radius = radius - side;
        let outer_bottom = if joined() { px(0.0) } else { radius };
        let bottom_radius = (outer_bottom - bottom).max(px(0.0));
        let ring = Painter::new()
            .round_rect_corners(
                outer,
                Corners {
                    top_left: radius,
                    top_right: radius,
                    bottom_left: outer_bottom,
                    bottom_right: outer_bottom,
                },
            )
            .round_rect_corners(
                inner,
                Corners {
                    top_left: top_radius,
                    top_right: top_radius,
                    bottom_left: bottom_radius,
                    bottom_right: bottom_radius,
                },
            );
        let vertical =
            |start, end| CanvasGradient::linear(point(px(0.0), px(start)), point(px(0.0), px(end)));
        let soft = color(if palette.high_contrast {
            palette.ink
        } else {
            Palette::CONTROL_EDGE
        });
        let paint = if focused {
            let accent = color(palette.focus);
            let split = h - bottom.0;
            ring.fill_style(
                vertical(split - 1.0, split + 1.0)
                    .add_color_stop(percentage(0.0), soft)
                    .add_color_stop(percentage(0.5), soft)
                    .add_color_stop(percentage(0.5), accent)
                    .add_color_stop(percentage(1.0), accent),
            )
        } else if palette.high_contrast || disabled {
            ring.fill_color(soft)
        } else {
            let soft = color(Palette::TEXT_FIELD_EDGE);
            let strong = color(Palette::TEXT_FIELD_EDGE_STRONG);
            let fade = 2.0 * FIELD_GRADIENT_FADE;
            let strong_at = round_to_nearest_pixel(px(FIELD_GRADIENT_FADE)).0;
            ring.fill_style(
                vertical(h - fade, h)
                    .add_color_stop(percentage(0.0), soft)
                    .add_color_stop(percentage(1.0 - strong_at / fade), strong)
                    .add_color_stop(percentage(1.0), strong),
            )
        };
        paint.fill_with(FillRule::EvenOdd)
    })
    .absolute()
    .inset_0()
    .pointer_events(PointerEvents::None)
    .accessibility_elements_hidden(true)
    .on_layout(move |bounds: &Bounds<Points>| extent.set(bounds.size))
}

pub(super) const BUTTON_COLUMN: f32 = 32.0;
const HELPER_BUTTON_GROUP: &str = "text-field-helper-button";
const GLYPH_SIZE: f32 = 12.0;
pub(super) enum HelperButton {
    Clear,
    /// `TextControlDeleteButton` spans the whole multi-line field.
    ClearStretch,
    Query,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn button(
    p: Palette,
    icon: Option<ImageSrc>,
    label: SharedString,
    disabled: Prop<bool>,
    on_press: Rc<dyn Fn()>,
    right: f32,
    width: f32,
    kind: HelperButton,
) -> impl IntoElement {
    let (height, inset_x, inset_y) = match kind {
        HelperButton::Clear => (Some(FIELD_HEIGHT), 0.0, 4.0), // AutoSuggestBoxDeleteButtonMargin
        HelperButton::ClearStretch => (None, 0.0, 4.0),
        HelperButton::Query => (Some(28.0), 1.0, 3.0), // AutoSuggestBoxInnerButtonMargin
    };
    view()
        .absolute()
        .right(px(right))
        .style_when(height.is_some(), |style| {
            style.top(px((FIELD_HEIGHT - height.unwrap_or(FIELD_HEIGHT)) / 2.0))
        })
        .style_when(height.is_none(), |style| style.top(px(0.0)).bottom(px(0.0)))
        .w(px(width))
        .style_when(height.is_some(), |style| style.h(px(height.unwrap_or(0.0))))
        .flex()
        .items_center()
        .justify_center()
        .group_named(HELPER_BUTTON_GROUP)
        .focusable(false)
        .role(AccessibilityRole::Button)
        .label(label)
        .disabled(disabled)
        .disabled_style(|style| style.opacity(0.4))
        .child(
            view()
                .absolute()
                .left(px(inset_x))
                .right(px(inset_x))
                .top(px(inset_y))
                .bottom(px(inset_y))
                .rounded(px(FIELD_RADIUS))
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .group_hover_named(HELPER_BUTTON_GROUP, move |style| {
                    style.bg(move || {
                        if disabled.get() {
                            AdaptiveColor::TRANSPARENT
                        } else {
                            p.subtle_fill_hover
                        }
                    })
                })
                .group_active_named(HELPER_BUTTON_GROUP, move |style| {
                    style.bg(move || {
                        if disabled.get() {
                            AdaptiveColor::TRANSPARENT
                        } else {
                            p.subtle_fill_pressed
                        }
                    })
                }),
        )
        .on_press(move || {
            if !disabled.get_untracked() {
                on_press();
            }
        })
        .child(match icon {
            Some(icon) => svg(icon)
                .size(px(GLYPH_SIZE))
                .text_color(move || {
                    if disabled.get() {
                        p.disabled_text
                    } else {
                        p.muted
                    }
                })
                .into_element(),
            None => text_label("×")
                .text_size(px(14.0))
                .text_color(p.muted)
                .into_element(),
        })
}

pub(super) fn fluent_glyph(name: &str) -> Option<ImageSrc> {
    icon_variant(name, GLYPH_SIZE as u16, IconStyle::Regular, None)
        .and_then(|variant| variant.svg_markup().ok())
        .map(|markup| ImageSrc::svg_markup(&markup))
}
