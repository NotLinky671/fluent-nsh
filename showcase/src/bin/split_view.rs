//! The SplitView specimen.
//!
//! WinUI Gallery's SplitView page: a navigation pane toggled from inside the
//! content, with buttons for the display mode, placement, open length, the
//! light-dismiss overlay and close veto, and a readout of the callbacks and
//! the pane's state. The sample area has its own background so the pane, the
//! content and the scrim stay distinguishable in screenshots.

use fluent_nsh::{
    controls::*,
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::element::element_ref;
use nsh_core::prelude::*;

/// The content surface inside the sample area.
const CONTENT_BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xb7d3f2, 0x102a43);
/// What shows through the SplitView where neither the pane nor the content
/// paints (the gap between them during an inline transition).
const SAMPLE_BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xd9c7f0, 0x2a1f3d);

fn mode_label(mode: SplitViewDisplayMode) -> &'static str {
    match mode {
        SplitViewDisplayMode::Overlay => "Overlay",
        SplitViewDisplayMode::Inline => "Inline",
        SplitViewDisplayMode::CompactOverlay => "CompactOverlay",
        SplitViewDisplayMode::CompactInline => "CompactInline",
    }
}

fn placement_label(placement: SplitViewPanePlacement) -> &'static str {
    match placement {
        SplitViewPanePlacement::Left => "Left",
        SplitViewPanePlacement::Right => "Right",
    }
}

fn on_off(on: bool) -> &'static str {
    if on { "On" } else { "Off" }
}

fn pane_body(clicks: Signal<u32>, palette: Palette) -> impl IntoElement {
    view()
        .flex_col()
        .items_start()
        .gap(px(8.0))
        .p(px(16.0))
        .child(
            text("Navigation")
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(18.0))
                .text_color(palette.ink),
        )
        .child(text("Mail").text_size(px(14.0)).text_color(palette.ink))
        .child(text("Calendar").text_size(px(14.0)).text_color(palette.ink))
        .child(text("Settings").text_size(px(14.0)).text_color(palette.ink))
        .child(fluent_button(
            "Pane item",
            ButtonAppearance::Default,
            false,
            move || clicks.update(|n| *n += 1),
        ))
}

fn example() -> impl IntoElement {
    let palette = FluentTheme::current().palette();
    let open = signal(false);
    let mode = signal(SplitViewDisplayMode::Overlay);
    let placement = signal(SplitViewPanePlacement::Left);
    let length = signal(320.0_f32);
    let scrim_on = signal(false);
    let veto = signal(false);
    let opening = signal(0_u32);
    let opened = signal(0_u32);
    let closing = signal(0_u32);
    let closed = signal(0_u32);
    let item_clicks = signal(0_u32);
    let trace = signal(SharedString::from("-"));
    let toggle = element_ref();

    let push = move |tag: &str| {
        trace.update(|s| *s = SharedString::from(format!("{s}{tag};")));
    };
    let events = SplitViewEvents::new()
        .on_pane_opening(move || {
            opening.update(|n| *n += 1);
            push("opening");
        })
        .on_pane_opened(move || {
            opened.update(|n| *n += 1);
            push("opened");
        })
        .on_pane_closing(move || {
            closing.update(|n| *n += 1);
            push("closing");
            veto.get_untracked()
        })
        .on_pane_closed(move || {
            closed.update(|n| *n += 1);
            push("closed");
        });

    let settings = SplitViewSettings::new()
        .display_mode(mode)
        .pane_placement(placement)
        // NaN is WinUI's `OpenPaneLength="Auto"`: the pane's measured width.
        .open_pane_length(length)
        .light_dismiss_overlay(computed(move || {
            if scrim_on.get() {
                LightDismissOverlayMode::On
            } else {
                LightDismissOverlayMode::Off
            }
        }))
        .focus_return(Some(toggle));

    let readout = move || {
        let length = length.get();
        let length = if length.is_nan() {
            "auto".to_owned()
        } else {
            format!("{length:.0}")
        };
        format!(
            "open={} mode={} placement={} length={} scrim={} veto={} opening={} opened={} closing={} closed={} items={} events={}",
            open.get(),
            mode_label(mode.get()),
            placement_label(placement.get()),
            length,
            on_off(scrim_on.get()),
            on_off(veto.get()),
            opening.get(),
            opened.get(),
            closing.get(),
            closed.get(),
            item_clicks.get(),
            trace.get(),
        )
    };

    let content = view()
        .size_full()
        .flex_col()
        .items_start()
        .gap(px(8.0))
        .p(px(24.0))
        .bg(CONTENT_BACKGROUND)
        .child(
            fluent_button("Toggle pane", ButtonAppearance::Accent, false, move || {
                open.update(|value| *value = !*value)
            })
            .element_ref(&toggle),
        )
        .child(text(readout).text_size(px(13.0)).text_color(palette.ink));

    let mode_button = |label: &'static str, value: SplitViewDisplayMode| {
        fluent_toggle_button(
            label,
            computed(move || mode.get() == value),
            false,
            move |checked| {
                if checked {
                    mode.set(value);
                }
            },
        )
    };
    let length_button = |label: &'static str, value: f32| {
        fluent_toggle_button(
            label,
            computed(move || {
                let current = length.get();
                if value.is_nan() {
                    current.is_nan()
                } else {
                    (current - value).abs() < 0.5
                }
            }),
            false,
            move |checked| {
                if checked {
                    length.set(value);
                }
            },
        )
    };

    let controls = view()
        .flex_row()
        .flex_wrap()
        .gap(px(8.0))
        .child(mode_button("Overlay mode", SplitViewDisplayMode::Overlay))
        .child(mode_button("Inline mode", SplitViewDisplayMode::Inline))
        .child(mode_button(
            "CompactOverlay mode",
            SplitViewDisplayMode::CompactOverlay,
        ))
        .child(mode_button(
            "CompactInline mode",
            SplitViewDisplayMode::CompactInline,
        ))
        .child(fluent_toggle_button(
            "Right placement",
            computed(move || placement.get() == SplitViewPanePlacement::Right),
            false,
            move |checked| {
                placement.set(if checked {
                    SplitViewPanePlacement::Right
                } else {
                    SplitViewPanePlacement::Left
                });
            },
        ))
        .child(length_button("Length 320", 320.0))
        .child(length_button("Length 256", 256.0))
        .child(length_button("Auto length", f32::NAN))
        .child(fluent_toggle_button(
            "Light dismiss overlay",
            scrim_on,
            false,
            move |checked| scrim_on.set(checked),
        ))
        .child(fluent_toggle_button(
            "Veto close",
            veto,
            false,
            move |checked| veto.set(checked),
        ));

    let sample = view()
        .relative()
        .w_full()
        .h(px(360.0))
        .overflow_hidden()
        .bg(SAMPLE_BACKGROUND)
        .label("SplitView sample")
        .child(fluent_split_view_with_events(
            open,
            settings,
            move |next| open.set(next),
            events,
            pane_body(item_clicks, palette),
            content,
        ));

    specimen(
        view()
            .flex_col()
            .items_start()
            .gap(px(16.0))
            .child(
                view()
                    .flex_col()
                    .gap(px(8.0))
                    .child(text("SplitView").text_size(px(28.0)).text_color(palette.ink))
                    .child(
                        text(
                            "A pane that opens over or beside its content, with a compact rail, light dismiss and placement on either edge.",
                        )
                        .text_size(px(14.0))
                        .text_color(palette.muted),
                    ),
            )
            .child(controls)
            .child(sample),
    )
}

#[component]
fn SplitViewSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "SplitView",
        FluentWindowOptions::default(),
        specimen_theme(),
        example,
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    // `--headless` runs the real window cloaked off screen, taskbar and
    // Alt+Tab (NSH headless mode) so automated review never occupies the
    // desktop, while drawing, input and pictures behave as on screen.
    let headless = std::env::args_os().skip(1).any(|arg| arg == "--headless");
    run_fluent_app(
        FluentAppRoot::of::<SplitViewSpecimen>(),
        FluentAppOptions {
            title: "SplitView".to_owned(),
            app_id: "dev.fluent.nsh.showcase.split_view".to_owned(),
            size: (760, 720),
            headless,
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
        ApproxTextEngine, Core, EventKind, EventPayload, MountItem, Points, Size,
        element::{JsEvent, Root},
    };
    use std::collections::HashMap;

    #[component]
    fn GallerySample() -> impl IntoElement {
        provide_context(specimen_theme().with_reduced_motion());
        example()
    }

    #[derive(Default)]
    struct Tree {
        labels: HashMap<u32, Option<String>>,
        texts: HashMap<u32, String>,
    }

    impl Tree {
        fn apply(&mut self, items: &[MountItem]) {
            for item in items {
                match item {
                    MountItem::ViewProps { id, props } => {
                        self.labels
                            .insert(*id, props.accessibility.label.as_deref().map(str::to_owned));
                    }
                    MountItem::AccessibilityLabel { id, label } => {
                        self.labels.insert(*id, label.as_deref().map(str::to_owned));
                    }
                    MountItem::Text { id, text, .. } => {
                        self.texts.insert(*id, text.text.clone());
                    }
                    MountItem::Delete { id } => {
                        self.labels.remove(id);
                        self.texts.remove(id);
                    }
                    _ => {}
                }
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

    fn settle(core: &mut Core<ApproxTextEngine>, tree: &mut Tree) {
        for _ in 0..6 {
            loop {
                let mut events = Vec::new();
                core.take_events(&mut events);
                if events.is_empty() {
                    break;
                }
                for event in events {
                    if let JsEvent::Event(id, kind, payload) = event {
                        core.component_event(id, kind, &payload);
                    }
                }
            }
            if let Some(batch) = core.commit() {
                tree.apply(&batch.items);
            }
            core.run_component_tasks();
        }
    }

    fn press(core: &mut Core<ApproxTextEngine>, tree: &mut Tree, label: &str) {
        let id = tree.by_label(label).unwrap_or_else(|| panic!("no {label}"));
        assert!(core.component_event(id, EventKind::Press, &EventPayload::None));
        settle(core, tree);
    }

    fn readout(tree: &Tree) -> String {
        tree.texts
            .values()
            .find(|text| text.starts_with("open="))
            .cloned()
            .expect("readout")
    }

    #[test]
    fn gallery_sample_toggles_switches_modes_and_reports_events() {
        let mut core = Core::new(
            ApproxTextEngine,
            Size {
                width: Points(760.),
                height: Points(720.),
            },
        );
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GallerySample>(|| ()));
        settle(&mut core, &mut tree);
        assert!(tree.has_text("SplitView"));
        assert!(tree.by_label("SplitView sample").is_some());
        assert!(readout(&tree).starts_with(
            "open=false mode=Overlay placement=Left length=320 scrim=Off veto=Off opening=0 opened=0 closing=0 closed=0 items=0 events=-"
        ));

        // Open from the content's button; reduced motion settles at once.
        press(&mut core, &mut tree, "Toggle pane");
        assert!(readout(&tree).starts_with(
            "open=true mode=Overlay placement=Left length=320 scrim=Off veto=Off opening=1 opened=1 closing=0 closed=0 items=0 events=-opening;opened;"
        ));
        // The pane content is interactive and does not dismiss.
        press(&mut core, &mut tree, "Pane item");
        let state = readout(&tree);
        assert!(state.contains(" items=1 "), "{state}");
        assert!(state.starts_with("open=true "), "{state}");

        // PaneClosing vetoes a light dismiss but not an app-driven close.
        press(&mut core, &mut tree, "Veto close");
        press(&mut core, &mut tree, "Toggle pane");
        assert!(readout(&tree).starts_with("open=false "));
        assert!(
            readout(&tree)
                .contains("closing=1 closed=1 items=1 events=-opening;opened;closing;closed;")
        );

        // Modes, placement and lengths feed the control.
        press(&mut core, &mut tree, "Inline mode");
        press(&mut core, &mut tree, "Right placement");
        press(&mut core, &mut tree, "Length 256");
        press(&mut core, &mut tree, "Auto length");
        press(&mut core, &mut tree, "Light dismiss overlay");
        assert!(readout(&tree).starts_with(
            "open=false mode=Inline placement=Right length=auto scrim=On veto=On opening=1 opened=1 closing=1 closed=1 items=1"
        ));
    }
}
