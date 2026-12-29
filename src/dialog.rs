use nsh_base::dialog;
use nsh_core::element::after_render;
use nsh_core::prelude::*;

use crate::{
    FluentTheme,
    controls::{
        ButtonAppearance, TextBlockSettings, TextTrimming, TextWrapping, fluent_button,
        fluent_text_block,
    },
};

// WinUI `ContentDialogOpenCloseThemeTransition` and the in-place
// `DialogShowingStates` transitions: the card scales about its centre from
// 105 % to 100 % on open (250 ms) and back on close (167 ms), while the card
// and the smoke layer fade together linearly in 83 ms.
const OPEN_SCALE_MS: f32 = 250.0;
const CLOSE_SCALE_MS: f32 = 167.0;
const OPACITY_MS: f32 = 83.0;
const SCALE_EASE: Easing = Easing::Bezier(0.0, 0.0, 0.0, 1.0);
const SCALE_POP: f32 = 1.05;
const SCALE_REST: f32 = 1.0;

// `ContentDialog_themeresources.xaml` sizes and spacing.
const MIN_WIDTH: f32 = 320.0;
const MAX_WIDTH: f32 = 548.0;
const MIN_HEIGHT: f32 = 184.0;
const MAX_HEIGHT: f32 = 756.0;
const PADDING: f32 = 24.0;
const TITLE_MARGIN_BOTTOM: f32 = 12.0;
const BUTTON_SPACING: f32 = 8.0;
const CORNER_RADIUS: f32 = 8.0;
const BORDER_WIDTH: f32 = 1.0;
const HIGH_CONTRAST_BORDER_WIDTH: f32 = 2.0;
const SHADOW_DEPTH: f32 = 32.0;

/// A centered Fluent ContentDialog with native modality and animated presence.
///
/// The primary action is the dialog's default button: it uses the accent style,
/// takes initial focus on every opening, and is leftmost; the default-style
/// Cancel button sits to its right and closes the dialog, as do Escape and the
/// Android back action. Clicking the smoke layer does not dismiss the dialog.
/// Focus returns to `trigger` after the exit motion unmounts the dialog.
pub fn fluent_dialog(
    open: Signal<bool>,
    title: &'static str,
    body: &'static str,
    primary: &'static str,
    trigger: ElementRef,
    on_confirm: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    fluent_dialog_with_focus_return(open, title, body, primary, trigger, on_confirm, || {})
}

/// Like [fluent_dialog], with a callback after requesting focus on `trigger`.
///
/// The request runs after the dialog unmounts, not on confirmation or while
/// the exit animation is playing. It is not a focus acknowledgement: the
/// callback also runs for a hidden, disabled, or removed trigger. Observe
/// [`ElementRef::on_focus_in`] for actual keyboard focus. To move focus to a
/// different control after confirmation, request it in this callback rather
/// than in `on_confirm`, while the dialog is still modal.
pub fn fluent_dialog_with_focus_return(
    open: Signal<bool>,
    title: &'static str,
    body: &'static str,
    primary: &'static str,
    trigger: ElementRef,
    on_confirm: impl Fn() + Clone + 'static,
    on_focus_return: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let accessibility = FluentTheme::current();
    let palette = accessibility.palette;
    let mounted = signal(false);
    let closing = signal(false);
    let was_open = signal(false);
    let generation = signal(0u64);
    let primary_button = element_ref();
    let unmount = {
        let on_focus_return = on_focus_return.clone();
        move || {
            closing.set(false);
            mounted.set(false);
            let on_focus_return = on_focus_return.clone();
            after_answer(move || {
                if !untracked(|| open.get()) {
                    trigger.focus();
                    on_focus_return();
                }
            });
        }
    };
    // Reopening during exit reuses the mounted dialog. Focus the default
    // button after the render that mounts it, so its element ref is attached.
    effect(move || {
        if open.get() && mounted.get() {
            after_render(move || {
                if open.get() {
                    primary_button.focus();
                }
            });
        }
    });
    let scale = animated_value(SCALE_POP);
    let opacity = animated_value(0.0);
    {
        let unmount = unmount.clone();
        effect(move || {
            let show = open.get();
            let was = was_open.get_untracked();
            if show == was {
                return;
            }
            was_open.set(show);
            let reduced = untracked(|| accessibility.reduced_motion());
            let id = generation.get_untracked().wrapping_add(1);
            generation.set(id);
            if show {
                let was_closing = closing.get_untracked();
                mounted.set(true);
                closing.set(false);
                if reduced {
                    scale.stop();
                    opacity.stop();
                    scale.set(SCALE_REST);
                    opacity.set(1.0);
                } else if was_closing {
                    // Interrupted exit: WinUI's transition continues from the
                    // live scale and opacity toward the shown state.
                    scale.timing(SCALE_REST, OPEN_SCALE_MS, SCALE_EASE);
                    opacity.timing(1.0, OPACITY_MS, Easing::Linear);
                } else {
                    scale.set(SCALE_POP);
                    opacity.set(0.0);
                    scale.timing(SCALE_REST, OPEN_SCALE_MS, SCALE_EASE);
                    opacity.timing(1.0, OPACITY_MS, Easing::Linear);
                }
            } else if untracked(|| mounted.get()) {
                if reduced {
                    scale.stop();
                    opacity.stop();
                    unmount();
                } else {
                    closing.set(true);
                    let end = scale.timing(SCALE_POP, CLOSE_SCALE_MS, SCALE_EASE);
                    opacity.timing(0.0, OPACITY_MS, Easing::Linear);
                    let unmount = unmount.clone();
                    spawn(async move {
                        if end.await && generation.get_untracked() == id && closing.get_untracked()
                        {
                            unmount();
                        }
                    });
                }
            }
        });
    }
    // Turning reduced motion on while open or closing snaps to the logical
    // end state instead of waiting for the animation to finish.
    {
        let unmount = unmount.clone();
        effect(move || {
            if !accessibility.reduced_motion() {
                return;
            }
            let id = generation.get_untracked().wrapping_add(1);
            if untracked(|| open.get()) {
                if untracked(|| mounted.get()) {
                    generation.set(id);
                    scale.stop();
                    opacity.stop();
                    scale.set(SCALE_REST);
                    opacity.set(1.0);
                }
            } else if untracked(|| closing.get()) {
                generation.set(id);
                scale.stop();
                opacity.stop();
                unmount();
            }
        });
    }

    let close = move || open.set(false);
    let confirm = move || {
        if open.get() {
            on_confirm();
            close();
        }
    };
    let border_width = if palette.high_contrast {
        HIGH_CONTRAST_BORDER_WIDTH
    } else {
        BORDER_WIDTH
    };
    view().child(when(mounted, move || {
        let confirm = confirm.clone();
        let interactive = move || {
            if open.get() {
                PointerEvents::Auto
            } else {
                PointerEvents::None
            }
        };
        dialog()
            .label(title)
            .accessibility_elements_hidden(move || !open.get())
            .animation(ModalAnimation::None)
            .close_on_escape(false)
            .close_on_backdrop_press(false)
            .on_cancel(close)
            .child(
                // `SmokeLayerBackground`: `ContentDialogSmokeFill`, fading with
                // the card. A press on it is swallowed, never a light dismiss.
                view()
                    .absolute()
                    .inset_0()
                    .bg(palette.scrim())
                    .bind_opacity(&opacity)
                    .focusable(false)
                    .pointer_events(interactive)
                    .accessibility_elements_hidden(true),
            )
            .child(
                view()
                    .absolute()
                    .inset_0()
                    .items_center()
                    .justify_center()
                    .pointer_events(PointerEvents::BoxNone)
                    .child(
                        view()
                            .w_full()
                            .min_w(px(MIN_WIDTH))
                            .max_w(px(MAX_WIDTH))
                            .min_h(px(MIN_HEIGHT))
                            .max_h(px(MAX_HEIGHT))
                            .flex_col()
                            .overflow_hidden()
                            .rounded(px(CORNER_RADIUS))
                            .bg(palette.canvas)
                            .border(px(border_width))
                            .border_color(palette.overlay_edge())
                            .style_with(move |style| palette.theme_shadow(style, SHADOW_DEPTH))
                            .bind_scale(&scale)
                            .bind_opacity(&opacity)
                            .pointer_events(interactive)
                            .child(
                                // Content area: `ContentDialogTopOverlay`, 24 DIP
                                // padding and the bottom separator.
                                view()
                                    .w_full()
                                    .p(px(PADDING))
                                    .bg(palette.content_dialog_top())
                                    .border_b(px(1.0))
                                    .border_b_color(palette.content_dialog_separator())
                                    .child(
                                        fluent_text_block(
                                            title,
                                            TextBlockSettings::new()
                                                .font_size(20.0)
                                                .semibold()
                                                .wrapping(TextWrapping::Wrap)
                                                .trimming(TextTrimming::None)
                                                .max_lines(2_u32),
                                        )
                                        .mb(px(TITLE_MARGIN_BOTTOM)),
                                    )
                                    .child(fluent_text_block(
                                        body,
                                        TextBlockSettings::new()
                                            .font_size(14.0)
                                            .wrapping(TextWrapping::Wrap)
                                            .trimming(TextTrimming::None),
                                    )),
                            )
                            .child(
                                // Command area: equal-width stretched buttons,
                                // primary (default) on the left, close on the right.
                                view()
                                    .w_full()
                                    .flex_row()
                                    .gap(px(BUTTON_SPACING))
                                    .p(px(PADDING))
                                    .child(
                                        fluent_button(
                                            primary,
                                            ButtonAppearance::Accent,
                                            false,
                                            confirm,
                                        )
                                        .flex_1()
                                        .element_ref(&primary_button),
                                    )
                                    .child(
                                        fluent_button(
                                            "Cancel",
                                            ButtonAppearance::Default,
                                            false,
                                            close,
                                        )
                                        .flex_1(),
                                    ),
                            ),
                    ),
            )
    }))
}

#[cfg(test)]
mod tests;
