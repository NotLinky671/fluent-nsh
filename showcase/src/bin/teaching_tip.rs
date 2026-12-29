//! WinUI Gallery TeachingTip samples: targeted, untargeted light-dismiss and
//! targeted hero content.

use fluent_nsh::{
    controls::*,
    theme::FluentTheme,
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::{specimen, specimen_theme};
use nsh_core::element::{ImageSrc, element_ref};
use nsh_core::prelude::*;

const SUNSET_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 320 180" preserveAspectRatio="xMidYMid slice">
<defs>
<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
<stop offset="0" stop-color="#2b1055"/>
<stop offset="0.55" stop-color="#e96443"/>
<stop offset="1" stop-color="#ffb347"/>
</linearGradient>
</defs>
<rect width="320" height="180" fill="url(#sky)"/>
<circle cx="204" cy="112" r="36" fill="#ffd27a"/>
<path d="M0 132 L70 105 L140 128 L210 98 L280 125 L320 112 L320 180 L0 180 Z" fill="#3a1c4f"/>
<path d="M0 152 L90 132 L180 150 L260 130 L320 146 L320 180 L0 180 Z" fill="#1f0f2e"/>
</svg>"##;

fn reason_label(reason: TeachingTipCloseReason) -> &'static str {
    match reason {
        TeachingTipCloseReason::CloseButton => "close-button",
        TeachingTipCloseReason::LightDismiss => "light-dismiss",
        TeachingTipCloseReason::Programmatic => "programmatic",
    }
}

fn state_text(
    p: fluent_nsh::theme::Palette,
    open: impl Fn() -> bool + 'static,
    opened: impl Fn() -> u32 + 'static,
    closed: impl Fn() -> SharedString + 'static,
    action_clicks: Option<impl Fn() -> u32 + 'static>,
) -> impl IntoElement {
    let action_clicks = action_clicks.map(|f| Box::new(f) as Box<dyn Fn() -> u32>);
    view().flex_row().gap(px(16.0)).child(
        text(move || {
            let mut line = format!(
                "Open: {} · Opened: {} · Closed: {}",
                open(),
                opened(),
                closed()
            );
            if let Some(clicks) = &action_clicks {
                line.push_str(&format!(" · Action clicks: {}", clicks()));
            }
            line
        })
        .text_size(px(14.0))
        .text_color(p.muted),
    )
}

fn example() -> impl IntoElement {
    let p = FluentTheme::current().palette();

    // Sample 1: targeted, title/subtitle, refresh icon, header close button.
    let target1 = element_ref();
    let open1 = signal(false);
    let opened1 = signal(0_u32);
    let closed1 = signal(SharedString::from("none"));
    let tip1 = fluent_teaching_tip_with_open(
        TeachingTipSettings::new()
            .title("This is the title")
            .subtitle("And this is the subtitle")
            .icon("arrow_sync")
            .target(&target1),
        computed(move || Some(open1.get())),
        false,
        TeachingTipEvents::new()
            .on_open_change(move |next| open1.set(next))
            .on_opened(move || opened1.update(|n| *n += 1))
            .on_closed(move |reason| closed1.set(SharedString::from(reason_label(reason)))),
    );

    // Sample 2: untargeted, light dismiss, action and close footer buttons.
    let open2 = signal(false);
    let opened2 = signal(0_u32);
    let closed2 = signal(SharedString::from("none"));
    let action_clicks = signal(0_u32);
    let tip2 = fluent_teaching_tip_with_open(
        TeachingTipSettings::new()
            .title("This is the title")
            .subtitle("And this is the subtitle")
            .action_button_content("Action button")
            .close_button_content("Close button")
            .is_light_dismiss_enabled(true)
            .placement_margin(EdgeInsets::all(px(20.0)))
            .preferred_placement(TeachingTipPlacementMode::Auto),
        computed(move || Some(open2.get())),
        false,
        TeachingTipEvents::new()
            .on_open_change(move |next| open2.set(next))
            .on_opened(move || opened2.update(|n| *n += 1))
            .on_action_button_click(move || action_clicks.update(|n| *n += 1))
            .on_closed(move |reason| closed2.set(SharedString::from(reason_label(reason)))),
    );

    // Sample 3: targeted bottom placement with hero content and body text.
    let target3 = element_ref();
    let open3 = signal(false);
    let opened3 = signal(0_u32);
    let closed3 = signal(SharedString::from("none"));
    let tip3 = fluent_teaching_tip_with_open(
        TeachingTipSettings::new()
            .title("This is the title")
            .subtitle("And this is the subtitle")
            .preferred_placement(TeachingTipPlacementMode::Bottom)
            .hero_content(|| {
                view()
                    .w_full()
                    .h(px(180.0))
                    .label("Sunset")
                    .child(
                        image(ImageSrc::svg_markup(SUNSET_SVG))
                            .size_full()
                            .object_fit(ResizeMode::Cover),
                    )
                    .into_element()
            })
            .content(|| {
                view()
                    .w_full()
                    .mt(px(16.0))
                    .child(
                        text("Description can go here")
                            .w_full()
                            .font_weight(FontWeight::NORMAL)
                            .text_size(px(14.0))
                            .line_height(px(20.0))
                            .text_color(FluentTheme::current().palette().ink)
                            .whitespace_normal(),
                    )
                    .into_element()
            })
            .target(&target3),
        computed(move || Some(open3.get())),
        false,
        TeachingTipEvents::new()
            .on_open_change(move |next| open3.set(next))
            .on_opened(move || opened3.update(|n| *n += 1))
            .on_closed(move |reason| closed3.set(SharedString::from(reason_label(reason)))),
    );

    let show_button = |target: ElementRef, open: Signal<bool>| {
        view().element_ref(&target).child(fluent_button(
            "Show TeachingTip",
            ButtonAppearance::Default,
            false,
            move || open.set(true),
        ))
    };

    let sample =
        |title: &'static str, target: ElementRef, open: Signal<bool>, state: AnyElement| {
            view()
                .flex_col()
                .items_start()
                .gap(px(8.0))
                .child(
                    text(title)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(16.0))
                        .text_color(p.ink),
                )
                .child(show_button(target, open))
                .child(state)
        };

    specimen(
        view()
            .items_start()
            .gap(px(24.0))
            .child(
                view()
                    .flex_col()
                    .gap(px(8.0))
                    .child(text("TeachingTip").text_size(px(28.0)).text_color(p.ink))
                    .child(
                        text("A transient tip that points at its target with a tail.")
                            .text_size(px(14.0))
                            .text_color(p.muted),
                    ),
            )
            .child(sample(
                "Targeted TeachingTip",
                target1,
                open1,
                state_text(
                    p,
                    move || open1.get(),
                    move || opened1.get(),
                    move || closed1.get(),
                    None::<fn() -> u32>,
                )
                .into_element(),
            ))
            .child(sample(
                "Non-targeted TeachingTip",
                element_ref(),
                open2,
                state_text(
                    p,
                    move || open2.get(),
                    move || opened2.get(),
                    move || closed2.get(),
                    Some(move || action_clicks.get()),
                )
                .into_element(),
            ))
            .child(sample(
                "Targeted TeachingTip with Hero Content",
                target3,
                open3,
                state_text(
                    p,
                    move || open3.get(),
                    move || opened3.get(),
                    move || closed3.get(),
                    None::<fn() -> u32>,
                )
                .into_element(),
            ))
            .child(tip1)
            .child(tip2)
            .child(tip3),
    )
}

#[component]
fn TeachingTipSpecimen() -> impl IntoElement {
    fluent_window(
        "main",
        "TeachingTip",
        FluentWindowOptions::default(),
        specimen_theme(),
        example,
    )
}

#[cfg(any(windows, target_os = "macos"))]
fn main() -> impl std::process::Termination {
    run_fluent_app(
        FluentAppRoot::of::<TeachingTipSpecimen>(),
        FluentAppOptions {
            title: "TeachingTip".to_owned(),
            app_id: "dev.fluent.nsh.showcase.teaching-tip".to_owned(),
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

        fn labels_with(&self, label: &str) -> Vec<u32> {
            let mut ids: Vec<u32> = self
                .labels
                .iter()
                .filter_map(|(id, current)| (current.as_deref() == Some(label)).then_some(*id))
                .collect();
            ids.sort();
            ids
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
        }
    }

    #[test]
    fn gallery_samples_open_action_close_and_show_hero() {
        let mut core = Core::new(
            ApproxTextEngine,
            Size {
                width: Points(720.),
                height: Points(560.),
            },
        );
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GallerySample>(|| ()));
        settle(&mut core, &mut tree);
        assert!(tree.has_text("TeachingTip"));
        assert!(!tree.has_text("This is the title"));
        assert_eq!(tree.labels_with("Show TeachingTip").len(), 3);

        // Sample 1: targeted with the refresh icon; header close button closes it.
        let buttons = tree.labels_with("Show TeachingTip");
        assert!(core.component_event(buttons[0], EventKind::Press, &EventPayload::None));
        settle(&mut core, &mut tree);
        assert!(tree.has_text("This is the title"));
        assert!(tree.has_text("And this is the subtitle"));
        assert!(tree.has_text("Open: true · Opened: 1 · Closed: none"));
        let close = tree.by_label("Close").expect("header close");
        assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
        settle(&mut core, &mut tree);
        assert!(tree.has_text("Open: false · Opened: 1 · Closed: close-button"));
        assert!(!tree.has_text("This is the title"));

        // Sample 2: untargeted light dismiss with action and close buttons.
        let buttons = tree.labels_with("Show TeachingTip");
        assert!(core.component_event(buttons[1], EventKind::Press, &EventPayload::None));
        settle(&mut core, &mut tree);
        assert!(tree.has_text("Action button"));
        assert!(tree.has_text("Close button"));
        assert!(tree.has_text("Open: true · Opened: 1 · Closed: none · Action clicks: 0"));
        let action = tree.by_label("Action button").expect("action button");
        assert!(core.component_event(action, EventKind::Press, &EventPayload::None));
        settle(&mut core, &mut tree);
        assert!(tree.has_text("Open: true · Opened: 1 · Closed: none · Action clicks: 1"));
        let close = tree.by_label("Close button").expect("footer close");
        assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
        settle(&mut core, &mut tree);
        assert!(tree.has_text("Open: false · Opened: 1 · Closed: close-button · Action clicks: 1"));
        assert!(!tree.has_text("Action button"));

        // Sample 3: targeted bottom placement with hero image and body text.
        let buttons = tree.labels_with("Show TeachingTip");
        assert!(core.component_event(buttons[2], EventKind::Press, &EventPayload::None));
        settle(&mut core, &mut tree);
        assert!(tree.has_text("Description can go here"));
        assert!(tree.by_label("Sunset").is_some());
        assert!(tree.has_text("Open: true · Opened: 1 · Closed: none"));
    }
}
