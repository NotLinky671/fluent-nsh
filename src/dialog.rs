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

/// Which command button in a [fluent_dialog_with_settings] is the default
/// action, mirroring WinUI `ContentDialog.DefaultButton`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentDialogButton {
    /// No default button: no command uses the Accent style, and Enter does not
    /// invoke a command while focus is outside the command area.
    None,
    /// The primary button is the default action.
    #[default]
    Primary,
    /// The close button is the default action.
    Close,
}

/// Command-button configuration for [fluent_dialog_with_settings].
///
/// `primary` and `close` mirror WinUI's `PrimaryButtonText` and
/// `CloseButtonText`: `None` or an empty label hides that button. When both
/// are hidden the command area is collapsed, as in WinUI's `NoneVisible`
/// state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogSettings {
    /// `PrimaryButtonText`. `None` or an empty label hides the primary button.
    pub primary: Option<&'static str>,
    /// `CloseButtonText`. `None` or an empty label hides the close button.
    pub close: Option<&'static str>,
    /// `DefaultButton`. A default that names a hidden button behaves as
    /// [`ContentDialogButton::None`].
    pub default_button: ContentDialogButton,
}

impl Default for DialogSettings {
    fn default() -> Self {
        Self {
            primary: None,
            close: None,
            default_button: ContentDialogButton::Primary,
        }
    }
}

impl DialogSettings {
    /// WinUI defaults: no button text and Primary as the default button.
    pub fn new() -> Self {
        Self::default()
    }

    /// `PrimaryButtonText`.
    pub fn primary(mut self, primary: &'static str) -> Self {
        self.primary = Some(primary);
        self
    }

    /// `CloseButtonText`.
    pub fn close(mut self, close: &'static str) -> Self {
        self.close = Some(close);
        self
    }

    /// `DefaultButton`.
    pub fn default_button(mut self, default_button: ContentDialogButton) -> Self {
        self.default_button = default_button;
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusTarget {
    Primary,
    Close,
}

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
    fluent_dialog_with_settings(
        open,
        title,
        body,
        DialogSettings::new().primary(primary).close("Cancel"),
        trigger,
        on_confirm,
        on_focus_return,
    )
}

/// A centered Fluent ContentDialog with configurable command buttons, following
/// WinUI `ContentDialog`'s `PrimaryButtonText`, `CloseButtonText` and
/// `DefaultButton` behavior.
///
/// A hidden default button behaves as [`ContentDialogButton::None`]: no command
/// uses Accent, and initial focus goes to the first visible command button.
/// The primary button sits left of the close button; each occupies half of the
/// command area, and a single visible button occupies the right half. Focus
/// returns to `trigger` after the exit motion unmounts the dialog.
pub fn fluent_dialog_with_settings(
    open: Signal<bool>,
    title: &'static str,
    body: &'static str,
    settings: DialogSettings,
    trigger: ElementRef,
    on_confirm: impl Fn() + Clone + 'static,
    on_focus_return: impl Fn() + Clone + 'static,
) -> impl IntoElement {
    let accessibility = FluentTheme::current();
    let palette = accessibility.palette;
    let primary_label = settings.primary.filter(|label| !label.is_empty());
    let close_label = settings.close.filter(|label| !label.is_empty());
    let has_primary = primary_label.is_some();
    let has_close = close_label.is_some();
    let has_commands = has_primary || has_close;
    let default_button = match settings.default_button {
        ContentDialogButton::Primary if has_primary => Some(FocusTarget::Primary),
        ContentDialogButton::Close if has_close => Some(FocusTarget::Close),
        _ => None,
    };
    let focus_target = default_button.or({
        if has_primary {
            Some(FocusTarget::Primary)
        } else if has_close {
            Some(FocusTarget::Close)
        } else {
            None
        }
    });
    let mounted = signal(false);
    let closing = signal(false);
    let was_open = signal(false);
    let generation = signal(0u64);
    let primary_button = element_ref();
    let close_button = element_ref();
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
    // button (or the first command button when there is none) after the render
    // that mounts it, so its element ref is attached.
    effect(move || {
        if open.get() && mounted.get() {
            after_render(move || {
                if open.get() {
                    match focus_target {
                        Some(FocusTarget::Primary) => primary_button.focus(),
                        Some(FocusTarget::Close) => close_button.focus(),
                        None => {}
                    }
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
                            .when(has_commands, move |card| {
                                let primary_is_default =
                                    default_button == Some(FocusTarget::Primary);
                                let close_is_default = default_button == Some(FocusTarget::Close);
                                let primary_appearance = if primary_is_default {
                                    ButtonAppearance::Accent
                                } else {
                                    ButtonAppearance::Default
                                };
                                let close_appearance = if close_is_default {
                                    ButtonAppearance::Accent
                                } else {
                                    ButtonAppearance::Default
                                };
                                let both_confirm = confirm.clone();
                                let single_confirm = confirm.clone();
                                card.child(
                                    // Command area: two equal `*` columns with an
                                    // 8 DIP spacer, primary left, close right; a
                                    // lone button sits in the right column, as in
                                    // WinUI's single-button visibility states.
                                    view()
                                        .w_full()
                                        .flex_row()
                                        .gap(px(BUTTON_SPACING))
                                        .p(px(PADDING))
                                        .when(has_primary && has_close, move |row| {
                                            row.child(
                                                fluent_button(
                                                    primary_label.expect("primary visible"),
                                                    primary_appearance,
                                                    false,
                                                    both_confirm.clone(),
                                                )
                                                .flex_1()
                                                .element_ref(&primary_button),
                                            )
                                            .child(
                                                fluent_button(
                                                    close_label.expect("close visible"),
                                                    close_appearance,
                                                    false,
                                                    close,
                                                )
                                                .flex_1()
                                                .element_ref(&close_button),
                                            )
                                        })
                                        .when(has_primary != has_close, move |row| {
                                            row.child(
                                                view()
                                                    .flex_1()
                                                    .min_w(px(0.0))
                                                    .pointer_events(PointerEvents::None)
                                                    .accessibility_elements_hidden(true),
                                            )
                                            .child(
                                                view().flex_1().min_w(px(0.0)).child(
                                                    if has_primary {
                                                        fluent_button(
                                                            primary_label.expect("primary visible"),
                                                            primary_appearance,
                                                            false,
                                                            single_confirm,
                                                        )
                                                        .w_full()
                                                        .element_ref(&primary_button)
                                                    } else {
                                                        fluent_button(
                                                            close_label.expect("close visible"),
                                                            close_appearance,
                                                            false,
                                                            close,
                                                        )
                                                        .w_full()
                                                        .element_ref(&close_button)
                                                    },
                                                ),
                                            )
                                        }),
                                )
                            }),
                    ),
            )
    }))
}

#[cfg(test)]
mod tests;
