//! Menu rows and the anchored flyout shared by drop-down and split buttons.

use nsh_base::{ContextMenuEvents, context_menu, menu_item};
use nsh_core::{
    element::{ElementRef, StyleRefinement, after_render, overlay},
    prelude::*,
};

use super::{CLEAR, button::BUTTON_RADIUS, interaction::focus};
use crate::{
    material::{ACRYLIC_FALLBACK, acrylic_style, acrylic_texture, transparency_enabled},
    theme::FluentTheme,
};

const MENU_RADIUS: f32 = 8.0;
const MENU_SHADOW_DEPTH: f32 = 32.0;
const MENU_SHADOW_BLEED: f32 = 32.0;
const MENU_GAP: f32 = 4.0;
// WinUI's FlyoutThemeMinWidth is 96 DIP, inside the presenter border.
const MENU_MIN_CONTENT_WIDTH: f32 = 96.0;
// WinUI MenuPopupThemeTransition: 250 ms reveal, 83 ms linear fade out.
const MENU_OPEN_MS: f32 = 250.0;
const MENU_CLOSE_MS: f32 = 83.0;
const MENU_CLOSED_RATIO: f32 = 0.5;

/// A text row in a menu flyout, WinUI's `MenuFlyoutItem`.
///
/// ```no_run
/// use fluent_nsh::controls::{fluent_drop_down_button, fluent_menu_item};
/// use nsh_core::prelude::*;
///
/// let row: nsh_base::MenuItemElement = fluent_menu_item("Save", false, || {}).min_w(px(120.0));
/// let button = fluent_drop_down_button("File", false, None, false, |_| {}, view().child(row));
/// ```
pub fn fluent_menu_item(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    select: impl Fn() + 'static,
) -> nsh_base::MenuItemElement {
    let label = label.into();
    menu_item_shell(label, disabled.into(), select)
        .child(text(label).accessibility_elements_hidden(true))
}

/// A menu row with a decorative leading icon. Size the icon for the 16 DIP slot.
/// The label alone supplies the row's accessible name.
pub fn fluent_menu_item_with_icon(
    label: impl Into<Prop<SharedString>>,
    disabled: impl Into<Prop<bool>>,
    select: impl Fn() + 'static,
    icon: impl IntoElement,
) -> nsh_base::MenuItemElement {
    let label = label.into();
    menu_item_shell(label, disabled.into(), select)
        // WinUI reserves 28 DIP before the text, including the 16 DIP icon.
        .gap(px(12.0))
        .child(
            view()
                .size(px(16.0))
                .flex_none()
                .items_center()
                .justify_center()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true)
                .child(icon),
        )
        .child(text(label).accessibility_elements_hidden(true))
}

fn menu_item_shell(
    label: Prop<SharedString>,
    disabled: Prop<bool>,
    select: impl Fn() + 'static,
) -> nsh_base::MenuItemElement {
    let palette = FluentTheme::current().palette;
    menu_item()
        .accessibility_label(Prop::bind(move || Some(label.get())))
        .disabled(disabled)
        .flex_row()
        .items_center()
        .mx(px(4.0))
        .my(px(2.0))
        // MenuFlyoutItemThemePaddingNarrow for desktop input.
        .px(px(11.0))
        .pt(px(4.0))
        .pb(px(5.0))
        .rounded(px(BUTTON_RADIUS))
        .text_size(px(14.0))
        // The 18 DIP line box matches the measured WinUI desktop row on NSH.
        .line_height(px(18.0))
        .text_color(move || {
            if disabled.get() {
                palette.disabled_text
            } else {
                palette.ink
            }
        })
        .hover(move |style| style.bg(palette.subtle_fill_hover))
        .active(move |style| style.bg(palette.subtle_fill_pressed))
        .focus_visible(move |style| focus(style, palette))
        .on_select(select)
}

/// The sliding menu surface, clipped by NSH's popup.
fn menu_surface(
    theme: FluentTheme,
    offset: &impl Animated,
    visible: impl Fn() -> bool + 'static,
    acrylic: impl Fn() -> bool + 'static,
    items: impl IntoElement,
) -> nsh_core::element::View {
    let palette = theme.palette;
    let border = if palette.high_contrast { 2.0 } else { 1.0 };
    view()
        .relative()
        .flex_col()
        .min_w(px(MENU_MIN_CONTENT_WIDTH + 2.0 * border))
        .rounded(px(MENU_RADIUS))
        .border(px(border))
        .border_color(palette.flyout_edge())
        // Like WinUI's transparent presenter, let the host backdrop show
        // through. Keep solid fallbacks in the popup itself: a menu may
        // extend beyond the window that owns the backdrop.
        .child(
            view()
                .absolute()
                .left(px(-border))
                .right(px(-border))
                .top(px(-border))
                .bottom(px(-border))
                .rounded(px(MENU_RADIUS))
                .bg(move || {
                    if palette.high_contrast {
                        palette.surface
                    } else if acrylic() {
                        CLEAR
                    } else {
                        ACRYLIC_FALLBACK
                    }
                })
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        // MenuFlyoutPresenterThemePadding: 0,2,0,2.
        .py(px(2.0))
        // The overlay stays anchored and clips this translated child. Move
        // its contents and border together, without scaling text.
        .bind_translate_y(offset)
        .opacity(move || f32::from(visible() || theme.reduced_motion()))
        .child(items)
}

fn menu_exit(style: StyleRefinement) -> StyleRefinement {
    style
        .opacity(0.0)
        .transition_opacity()
        .duration(MENU_CLOSE_MS)
        .ease_linear()
}

// NSH 0.9 draws anchored menus into separate native windows. A backdrop
// filter there samples transparent pixels, not the page. Paint it alongside
// the shadow in the owner's unanchored overlay, below the native menu.
fn menu_backdrop(
    theme: FluentTheme,
    placement: Signal<Option<(Placement, Bounds<Points>)>>,
    offset: &impl Animated,
    open: impl Fn() -> bool + 'static,
    acrylic: impl Fn() -> bool + Copy + 'static,
) -> nsh_core::element::View {
    let pad = MENU_SHADOW_BLEED;
    let panel = move |style: StyleRefinement| {
        let Some((side, bounds)) = placement.get() else {
            return style.size_0();
        };
        let top = if side == Placement::Top {
            pad
        } else {
            MENU_GAP
        };
        style
            .left(px(pad))
            .top(px(top))
            .w(bounds.size.width)
            .h(bounds.size.height)
            .rounded(px(MENU_RADIUS))
    };
    // Clip the moving shadow on the trigger side. The other three sides
    // leave room for the blur outside the popup's clip.
    view()
        .absolute()
        .overflow_hidden()
        .pointer_events(PointerEvents::None)
        .style_with(move |style| {
            let Some((side, bounds)) = placement.get() else {
                return style.size_0();
            };
            let top = if side == Placement::Top {
                pad
            } else {
                MENU_GAP
            };
            style
                .left(px(bounds.origin.x.0 - pad))
                .top(px(bounds.origin.y.0 - top))
                .w(px(bounds.size.width.0 + 2.0 * pad))
                .h(px(bounds.size.height.0 + pad + MENU_GAP))
        })
        .style_with(move |style| {
            if open() {
                style
            } else if theme.reduced_motion() {
                style.opacity(0.0)
            } else {
                menu_exit(style)
            }
        })
        .child(
            view()
                .absolute()
                .style_with(panel)
                .style_when(true, move |style| {
                    theme.palette.theme_shadow(style, MENU_SHADOW_DEPTH)
                })
                .pointer_events(PointerEvents::None)
                .bind_translate_y(offset),
        )
        // The popup clips its sliding content to the final rounded bounds.
        // Match that clip here without cutting off the shadow's bleed.
        .child(
            view().absolute().style_with(panel).overflow_hidden().child(
                view()
                    .size_full()
                    .rounded(px(MENU_RADIUS))
                    .overflow_hidden()
                    .bind_translate_y(offset)
                    .style_when(acrylic, acrylic_style)
                    .child(when(acrylic, || {
                        image(acrylic_texture())
                            .size_full()
                            .object_fit(ResizeMode::Stretch)
                    })),
            ),
        )
}

/// The app-driven menu popup shared by DropDownButton and SplitButton: the
/// entrance motion, the dismiss shield, the shadow and the focus handoff,
/// around whatever `trigger` the caller places.
///
/// `change` receives every open or close request the popup itself makes — a
/// menu selection or an outside press — so the caller owns the state.
pub(super) fn anchored_menu(
    theme: FluentTheme,
    is_open: impl Fn() -> bool + Copy + 'static,
    change: impl Fn(bool) + Copy + 'static,
    focus: ElementRef,
    trigger: impl IntoElement,
    items: impl IntoElement,
) -> impl IntoElement {
    let surface_ref = element_ref();
    let was_open = stored(false);
    effect(move || {
        let open = is_open();
        if was_open.replace(open) && !open {
            after_render(move || focus.focus_back(surface_ref));
        }
    });
    let offset = animated_value(0.0);
    let placement = signal(None::<(Placement, Bounds<Points>)>);
    let positioned = move || placement.get().is_some();
    let effects = signal(false);
    let host = signal(None::<Bounds<Points>>);
    let acrylic = move || {
        let (Some((_, menu)), Some(area)) = (placement.get(), host.get()) else {
            return false;
        };
        effects.get()
            && menu.origin.x >= area.origin.x
            && menu.origin.y >= area.origin.y
            && menu.right() <= area.right()
            && menu.bottom() <= area.bottom()
    };
    let generation = stored(0_u64);
    effect(move || {
        if theme.reduced_motion() {
            // Cancel an in-flight entrance if the system preference changes.
            generation.replace(generation.get().wrapping_add(1));
            offset.set(0.0);
        }
    });
    // The native ContextMenu focuses its first enabled item on an app-driven
    // opening. The Button supplies activation and the expanded state.
    let mut menu = context_menu()
        .disabled(true)
        .popup_style(|style| style.rounded(px(MENU_RADIUS)));
    if !theme.app_reduced_motion() {
        menu = menu.popup_ending_style(menu_exit);
    }
    let menu = menu
        .on_position(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::Position(side, bounds, _) = event {
                let first_position = placement.get_untracked().is_none();
                if first_position {
                    effects.set(!theme.palette.high_contrast && transparency_enabled());
                }
                if first_position && !theme.reduced_motion() {
                    // Measure the actual placed viewport, including a possible
                    // flip above the trigger. The first visible frame is offset.
                    let direction = if *side == Placement::Top { 1.0 } else { -1.0 };
                    offset.set(direction * bounds.size.height.0 * MENU_CLOSED_RATIO);
                    let id = generation.get();
                    request_animation_frame(move |_| {
                        if generation.get() == id {
                            offset.timing(0.0, MENU_OPEN_MS, Easing::Bezier(0.0, 0.0, 0.0, 1.0));
                        }
                    });
                }
                placement.set(Some((*side, *bounds)));
            }
        })
        .on_close(move || {
            generation.replace(generation.get().wrapping_add(1));
            offset.set(0.0);
            placement.set(None);
            host.set(None);
        })
        .open(move || Some(is_open()))
        .offset(px(MENU_GAP))
        // A geometry-only sibling, not an ancestor of the real trigger.
        // NSH's ContextMenu can cancel descendant touch presses on hold even
        // with disabled(true). This anchor cannot receive those touches.
        .trigger(
            view()
                .size_full()
                .pointer_events(PointerEvents::None)
                .accessibility_elements_hidden(true),
        )
        .on_open_change(move |event: &ContextMenuEvents| {
            if let ContextMenuEvents::OpenChange(false, _) = event {
                change(false);
            }
        })
        .child(menu_surface(theme, &offset, positioned, acrylic, items).element_ref(&surface_ref));

    // Mount the transparent hit target below the menu so NSH's native
    // outside-press listener can dismiss it without activating the page.
    view()
        .child(when(
            move || is_open() || positioned(),
            move || {
                overlay()
                    .pointer_events(move || {
                        if is_open() {
                            PointerEvents::Auto
                        } else {
                            PointerEvents::None
                        }
                    })
                    .inset_0()
                    .focusable(false)
                    .accessibility_elements_hidden(true)
                    .on_context_menu(|_: &ContextMenuEvent| {})
                    .on_press(|| {})
                    .when(!theme.palette.high_contrast, move |shield| {
                        shield
                            .on_layout(move |area: &Bounds<Points>| host.set(Some(*area)))
                            .child(menu_backdrop(theme, placement, &offset, is_open, acrylic))
                    })
            },
        ))
        .relative()
        .child(
            view()
                .absolute()
                .inset_0()
                .pointer_events(PointerEvents::BoxNone)
                .child(menu.size_full().pointer_events(PointerEvents::BoxNone)),
        )
        .child(trigger)
}
