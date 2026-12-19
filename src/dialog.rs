use nsh_base::dialog;
use nsh_core::prelude::*;

use crate::{
    FluentTheme,
    controls::{ButtonAppearance, fluent_button},
};

const DURATION_MS: f32 = 250.0;
const ENTER: Easing = Easing::Bezier(0.0, 0.0, 0.0, 1.0);
const EXIT: Easing = Easing::Bezier(0.8, 0.0, 0.78, 1.0);
const SCRIM: Easing = Easing::Bezier(0.33, 0.0, 0.67, 1.0);

/// A centered Fluent dialog with native modality and animated presence.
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
    let cancel_button = element_ref();
    // Reopening during exit reuses the mounted dialog. Reset focus on each
    // opening, not just on mount or when the motion preference changes.
    effect(move || {
        if open.get() {
            after_answer(move || {
                if open.get() {
                    cancel_button.focus();
                }
            });
        }
    });
    let surface = animated_value(0.0);
    let scrim = animated_value(0.0);
    let scale = surface.interpolate(&[0.0, 1.0], &[0.85, 1.0]);
    let unmount = move || {
        mounted.set(false);
        let on_focus_return = on_focus_return.clone();
        after_answer(move || {
            if !untracked(|| open.get()) {
                trigger.focus();
                on_focus_return();
            }
        });
    };
    effect(move || {
        let show = open.get();
        if accessibility.reduced_motion() {
            surface.set(f32::from(show));
            scrim.set(f32::from(show));
            if show {
                mounted.set(true);
            } else if untracked(|| mounted.get()) {
                unmount();
            }
        } else if show {
            mounted.set(true);
            surface.timing(1.0, DURATION_MS, ENTER);
            scrim.timing(1.0, DURATION_MS, SCRIM);
        } else if untracked(|| mounted.get()) {
            let end = surface.timing(0.0, DURATION_MS, EXIT);
            scrim.timing(0.0, DURATION_MS, SCRIM);
            let unmount = unmount.clone();
            spawn(async move {
                if end.await && !open.get() {
                    unmount();
                }
            });
        }
    });

    let close = move || open.set(false);
    let confirm = move || {
        if open.get() {
            on_confirm();
            close();
        }
    };
    view().child(when(mounted, move || {
        let confirm = confirm.clone();
        let disabled = Prop::bind(move || !open.get());
        dialog()
            .label(title)
            .accessibility_elements_hidden(move || !open.get())
            .animation(ModalAnimation::None)
            .close_on_escape(false)
            .close_on_backdrop_press(false)
            .on_cancel(close)
            .child(
                view()
                    .absolute()
                    .inset_0()
                    .bg(palette.scrim())
                    .when(!palette.high_contrast, |view| view.bind_opacity(&scrim))
                    .focusable(false)
                    .pointer_events(move || {
                        if open.get() {
                            PointerEvents::Auto
                        } else {
                            PointerEvents::None
                        }
                    })
                    .accessibility_elements_hidden(true)
                    .on_press(close),
            )
            .child(
                view()
                    .absolute()
                    .inset_0()
                    .items_center()
                    .justify_center()
                    .p_4()
                    .pointer_events(PointerEvents::BoxNone)
                    .child(
                        view()
                            .w_full()
                            // `ContentDialogMinWidth` / `ContentDialogMaxWidth`.
                            .min_w(px(320.0))
                            .max_w(px(548.0))
                            .gap_2()
                            .p_6()
                            .rounded(px(8.0))
                            .bg(palette.canvas)
                            .border_1()
                            .border_color(palette.overlay_edge())
                            .when(!palette.high_contrast, |view| view.shadow_lg())
                            .bind_scale(&scale)
                            .bind_opacity(&surface)
                            .child(
                                text(title)
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(palette.ink),
                            )
                            .child(text(body).text_size(px(14.0)).text_color(palette.ink))
                            .child(
                                view()
                                    .flex_row()
                                    .justify_end()
                                    .gap_2()
                                    .pt_2()
                                    .child(
                                        fluent_button(
                                            "Cancel",
                                            ButtonAppearance::Default,
                                            disabled,
                                            close,
                                        )
                                        .element_ref(&cancel_button),
                                    )
                                    .child(fluent_button(
                                        primary,
                                        ButtonAppearance::Accent,
                                        disabled,
                                        confirm,
                                    )),
                            ),
                    ),
            )
    }))
}
