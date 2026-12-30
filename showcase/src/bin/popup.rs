//! WinUI Gallery Popup sample: a popup opened with offsets and light dismiss.
//!
//! The sample follows `PopupPage.xaml`: a "Show Popup (using Offset)" button,
//! a 240 DIP card with the "Simple Popup" heading and a Close button, and the
//! `IsLightDismissEnabled`, `HorizontalOffset` and `VerticalOffset` options.
//! The Gallery page sets no `ChildTransitions`; this specimen plays the Learn
//! sample's `<PopupThemeTransition />` with a 50 DIP slide from the trigger
//! side (`FromHorizontalOffset="-50"`) so the open is visible in both themes,
//! unless `--no-transition` asks for the Gallery's instant open. `--slide`
//! demonstrates a placement target with `FromVerticalOffset` instead.
//! `--no-light-dismiss` starts with light dismiss off, `--overlay-on` shows
//! the smoke overlay (`LightDismissOverlayMode="On"`), and `--near-bottom`
//! pushes the sample to the bottom edge to check the flip of a placement that
//! does not fit.

use fluent_nsh::{
    controls::*,
    theme::FluentTheme,
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::prelude::*;

/// WinUI's `PopupThemeTransition` slide distance used by the Flyout and picker
/// overlays.
const SLIDE_DISTANCE: f32 = 50.0;

fn example() -> impl IntoElement {
    let p = FluentTheme::current().palette();
    let args = std::env::args_os().collect::<Vec<_>>();
    let has = |flag: &str| args.iter().any(|arg| arg == flag);
    let no_transition = has("--no-transition");
    let slide = has("--slide");
    let no_light_dismiss = has("--no-light-dismiss");
    let overlay_on = has("--overlay-on");
    let near_bottom = has("--near-bottom");

    let open = signal(Some(false));
    let opened = signal(0_u32);
    let closed = signal(0_u32);
    let placement = signal(SharedString::from("Auto"));
    let light_dismiss = signal(!no_light_dismiss);
    let horizontal = signal(if slide { 0.0 } else { 200.0 });
    let vertical = signal(0.0);

    let show = element_ref();
    let transition = if no_transition {
        None
    } else if slide {
        // From the target's side towards the placed position: downward when
        // the popup opens below the target, upward when it flips above it.
        Some(
            PopupThemeTransition::new().from_vertical_offset(if near_bottom {
                SLIDE_DISTANCE
            } else {
                -SLIDE_DISTANCE
            }),
        )
    } else {
        // The card sits 200 DIP right of the Show button; slide it in from
        // the button's side.
        Some(PopupThemeTransition::new().from_horizontal_offset(-SLIDE_DISTANCE))
    };
    let settings = PopupSettings::new()
        .placement_target(if slide { Some(show) } else { None })
        .desired_placement(if slide {
            PopupPlacementMode::BottomEdgeAlignedLeft
        } else {
            PopupPlacementMode::Auto
        })
        .horizontal_offset(computed(move || horizontal.get() as f32))
        .vertical_offset(computed(move || vertical.get() as f32))
        .light_dismiss(light_dismiss)
        .light_dismiss_overlay(if overlay_on {
            LightDismissOverlayMode::On
        } else {
            LightDismissOverlayMode::Auto
        })
        .transition(transition)
        .focus_return(Some(show));
    let events = PopupEvents::new()
        .opened(move || opened.update(|n| *n += 1))
        .closed(move || closed.update(|n| *n += 1))
        .actual_placement_changed(move |mode| {
            placement.set(SharedString::from(format!("{mode:?}")));
        });
    let popup = fluent_popup_with_events(
        open,
        false,
        move |next| open.set(Some(next)),
        settings,
        events,
        move || {
            view()
                .min_w(px(240.0))
                .p(px(16.0))
                .bg(p.surface)
                .border(px(1.0))
                .border_color(p.surface_stroke())
                .rounded(px(8.0))
                .flex_col()
                .gap(px(8.0))
                .child(text("Simple Popup").text_size(px(16.0)).text_color(p.ink))
                .child(fluent_button(
                    "Close",
                    ButtonAppearance::Default,
                    false,
                    move || open.set(Some(false)),
                ))
                .into_element()
        },
    );

    let sample = view()
        .relative()
        .child(
            fluent_button(
                "Show Popup (using Offset)",
                ButtonAppearance::Default,
                false,
                move || open.set(Some(true)),
            )
            .element_ref(&show),
        )
        .child(view().absolute().left(px(0.0)).top(px(0.0)).child(popup));

    let options = view()
        .flex_shrink_0()
        .flex_col()
        .gap(px(8.0))
        .child(fluent_toggle_switch_with_content(
            "IsLightDismissEnabled",
            Some(SharedString::from("True")),
            Some(SharedString::from("False")),
            light_dismiss,
            computed(move || open.get().unwrap_or(false)),
            move |on| light_dismiss.set(on),
        ))
        .child(view().w(px(280.0)).child(fluent_slider(
            "HorizontalOffset",
            horizontal,
            SliderSettings {
                min: (-100.0).into(),
                max: 500.0.into(),
                step: 10.0.into(),
                ..Default::default()
            },
            move |value| horizontal.set(value.round()),
        )))
        .child(view().w(px(280.0)).child(fluent_slider(
            "VerticalOffset",
            vertical,
            SliderSettings {
                min: (-100.0).into(),
                max: 100.0.into(),
                step: 10.0.into(),
                ..Default::default()
            },
            move |value| vertical.set(value.round()),
        )))
        .child(
            text(move || {
                SharedString::from(format!(
                    "IsOpen: {}",
                    if open.get().unwrap_or(false) {
                        "true"
                    } else {
                        "false"
                    }
                ))
            })
            .text_size(px(14.0))
            .text_color(p.ink),
        )
        .child(
            text(move || SharedString::from(format!("Opened: {}", opened.get())))
                .text_size(px(14.0))
                .text_color(p.ink),
        )
        .child(
            text(move || SharedString::from(format!("Closed: {}", closed.get())))
                .text_size(px(14.0))
                .text_color(p.ink),
        )
        .child(
            text(move || SharedString::from(format!("ActualPlacement: {}", placement.get())))
                .text_size(px(14.0))
                .text_color(p.ink),
        )
        .child(
            text(move || SharedString::from(format!("HorizontalOffset: {:.0}", horizontal.get())))
                .text_size(px(14.0))
                .text_color(p.ink),
        )
        .child(
            text(move || SharedString::from(format!("VerticalOffset: {:.0}", vertical.get())))
                .text_size(px(14.0))
                .text_color(p.ink),
        );

    specimen(
        view()
            .items_start()
            .gap(px(24.0))
            .child(
                view()
                    .flex_col()
                    .gap(px(8.0))
                    .child(text("Popup").text_size(px(28.0)).text_color(p.ink))
                    .child(
                        text("Displays content on top of existing content, within the bounds of the application window.")
                            .text_size(px(14.0))
                            .text_color(p.muted),
                    ),
            )
            .when(near_bottom, |v| v.child(view().h(px(360.0))))
            .child(
                view()
                    .flex_row()
                    .items_start()
                    .gap(px(32.0))
                    .child(sample)
                    .child(options),
            ),
    )
}

#[component]
fn PopupSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "Popup",
        FluentWindowOptions::default(),
        specimen_theme(),
        example,
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<PopupSpecimen>(),
        FluentAppOptions {
            title: "Popup".to_owned(),
            app_id: "dev.fluent.nsh.showcase.popup".to_owned(),
            size: (720, 560),
            ..Default::default()
        },
    )
}
#[cfg(not(any(windows, target_os = "macos")))]
fn main() {}

#[cfg(test)]
mod tests {
    use super::*;
    use nsh_core::{
        ApproxTextEngine, Core, EventKind, EventPayload, MountItem, Points, Size, element::Root,
    };
    use std::collections::HashMap;

    #[component]
    fn GallerySample() -> impl IntoElement {
        example()
    }

    #[derive(Default)]
    struct Tree {
        labels: HashMap<u32, Option<String>>,
        texts: HashMap<u32, String>,
    }

    impl Tree {
        fn commit(&mut self, core: &mut Core<ApproxTextEngine>) {
            if let Some(batch) = core.commit() {
                for item in batch.items {
                    match item {
                        MountItem::ViewProps { id, props } => {
                            self.labels.insert(
                                id,
                                props.accessibility.label.as_deref().map(str::to_owned),
                            );
                        }
                        MountItem::AccessibilityLabel { id, label } => {
                            self.labels.insert(id, label.as_deref().map(str::to_owned));
                        }
                        MountItem::Text { id, text, .. } => {
                            self.texts.insert(id, text.text.clone());
                        }
                        MountItem::Delete { id } => {
                            self.labels.remove(&id);
                            self.texts.remove(&id);
                        }
                        _ => {}
                    }
                }
            }
        }

        fn settle(&mut self, core: &mut Core<ApproxTextEngine>) {
            for _ in 0..6 {
                let mut events = Vec::new();
                core.take_events(&mut events);
                for event in events {
                    if let nsh_core::element::JsEvent::Event(id, kind, payload) = event {
                        core.component_event(id, kind, &payload);
                    }
                }
                self.commit(core);
            }
        }

        fn has_text(&self, text: &str) -> bool {
            self.texts.values().any(|t| t == text)
        }

        fn by_label(&self, label: &str) -> Option<u32> {
            self.labels
                .iter()
                .find_map(|(id, current)| (current.as_deref() == Some(label)).then_some(*id))
        }
    }

    #[test]
    fn gallery_sample_opens_and_closes_the_popup() {
        let mut core = Core::new(
            ApproxTextEngine,
            Size {
                width: Points(720.),
                height: Points(560.),
            },
        );
        core.mount_root(&Root::new::<GallerySample>(|| ()));
        let mut tree = Tree::default();
        tree.settle(&mut core);
        assert!(tree.has_text("Popup"));
        assert!(tree.has_text("Show Popup (using Offset)"));
        assert!(tree.has_text("IsLightDismissEnabled"));
        assert!(tree.has_text("HorizontalOffset"));
        assert!(tree.has_text("VerticalOffset"));
        assert!(tree.has_text("IsOpen: false"));
        assert!(tree.has_text("Opened: 0"));
        assert!(tree.has_text("Closed: 0"));
        assert!(tree.has_text("ActualPlacement: Auto"));
        assert!(tree.has_text("HorizontalOffset: 200"));
        assert!(tree.has_text("VerticalOffset: 0"));
        assert!(!tree.has_text("Simple Popup"));

        let show = tree
            .by_label("Show Popup (using Offset)")
            .expect("show button");
        assert!(core.component_event(show, EventKind::Press, &EventPayload::None));
        tree.settle(&mut core);
        assert!(tree.has_text("Simple Popup"));
        assert!(tree.has_text("IsOpen: true"));
        assert!(tree.has_text("Opened: 1"));
        assert!(tree.has_text("Closed: 0"));

        let close = tree.by_label("Close").expect("close button");
        assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
        tree.settle(&mut core);
        assert!(tree.has_text("IsOpen: false"));
        assert!(tree.has_text("Closed: 1"));
    }
}
