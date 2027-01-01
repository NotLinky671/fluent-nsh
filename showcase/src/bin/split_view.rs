//! The SplitView specimen.
//!
//! WinUI Gallery's SplitView page: a sample area on the left with a navigation
//! pane (four links with their Fluent System Icons) over the content, and the
//! Gallery's options card on the right for IsPaneOpen, Placement, DisplayMode,
//! PaneBackground, OpenPaneLength and CompactPaneLength.

use fluent_nsh::{
    controls::*,
    icons::{IconStyle, icon_variant},
    theme::{FluentTheme, Palette},
    window::{FluentAppOptions, FluentAppRoot, FluentWindowOptions, fluent_window, run_fluent_app},
};
use fluent_nsh_showcase::specimen_theme;
use nsh_base::SelectItem;
use nsh_core::element::{AnyElement, ImageSrc};
use nsh_core::prelude::*;

/// `CardBackgroundFillColorDefaultBrush` under the options.
const OPTIONS_BACKGROUND: AdaptiveColor = AdaptiveColor::rgb(0xfbfbfb, 0x2b2b2b);
/// `DividerStrokeColorDefaultBrush` on the card's left edge.
const OPTIONS_DIVIDER: AdaptiveColor = AdaptiveColor::rgb(0xe5e5e5, 0x3a3a3a);
/// The Gallery's default `PaneBackground` choice: the theme's chrome brush.
const PANE_BACKGROUND_DEFAULT: &str = "SystemControlBackgroundChromeMediumLowBrush";
const NAV_LINKS: [(&str, &str); 4] = [
    ("People", "people"),
    ("Globe", "globe"),
    ("Message", "chat"),
    ("Mail", "mail"),
];

fn mode_key(mode: SplitViewDisplayMode) -> &'static str {
    match mode {
        SplitViewDisplayMode::Inline => "Inline",
        SplitViewDisplayMode::CompactInline => "CompactInline",
        SplitViewDisplayMode::Overlay => "Overlay",
        SplitViewDisplayMode::CompactOverlay => "CompactOverlay",
    }
}

fn mode_value(key: &str) -> SplitViewDisplayMode {
    match key {
        "Inline" => SplitViewDisplayMode::Inline,
        "Overlay" => SplitViewDisplayMode::Overlay,
        "CompactOverlay" => SplitViewDisplayMode::CompactOverlay,
        _ => SplitViewDisplayMode::CompactInline,
    }
}

fn pane_background(key: &str) -> Option<AdaptiveColor> {
    match key {
        "Red" => Some(AdaptiveColor::rgb(0xff0000, 0xff0000)),
        "Blue" => Some(AdaptiveColor::rgb(0x0000ff, 0x0000ff)),
        "Green" => Some(AdaptiveColor::rgb(0x008000, 0x008000)),
        _ => None,
    }
}

/// A Fluent System Icon from the pinned open-source catalogue, tinted with the
/// theme's text colour (`currentColor`).
fn icon_glyph(name: &str, size: u16, color: AdaptiveColor) -> AnyElement {
    let image = icon_variant(name, size, IconStyle::Regular, None)
        .and_then(|variant| variant.svg_markup().ok())
        .map(|markup| ImageSrc::svg_markup(&markup));
    match image {
        Some(image) => svg(image)
            .size(px(f32::from(size)))
            .text_color(color)
            .accessibility_elements_hidden(true)
            .into_element(),
        None => view().size(px(f32::from(size))).into_element(),
    }
}

fn nav_item(
    label: &'static str,
    icon: &'static str,
    page: Signal<SharedString>,
    is_open: Signal<bool>,
    mode: Signal<SplitViewDisplayMode>,
    placement: Signal<SplitViewPanePlacement>,
) -> impl IntoElement {
    let palette = FluentTheme::current().palette();
    let face = when(
        move || !is_open.get() && mode.get().has_compact_rail(),
        move || {
            when(
                move || placement.get() == SplitViewPanePlacement::Right,
                move || {
                    view()
                        .w_full()
                        .h_full()
                        .flex_row()
                        .items_center()
                        .justify_end()
                        .pr(px(14.0))
                        .child(icon_glyph(icon, 20, palette.ink))
                },
            )
            .otherwise(move || {
                view()
                    .w_full()
                    .h_full()
                    .flex_row()
                    .items_center()
                    .pl(px(18.0))
                    .child(icon_glyph(icon, 20, palette.ink))
            })
        },
    )
    .otherwise(move || {
        when(
            move || placement.get() == SplitViewPanePlacement::Right,
            move || {
                view()
                    .w_full()
                    .h_full()
                    .flex_row()
                    .items_center()
                    .pl(px(16.0))
                    .pr(px(14.0))
                    .child(
                        text(label)
                            .flex_1()
                            .min_w(px(0.0))
                            .mr(px(24.0))
                            .text_size(px(14.0))
                            .text_color(palette.ink),
                    )
                    .child(icon_glyph(icon, 20, palette.ink))
            },
        )
        .otherwise(move || {
            view()
                .w_full()
                .h_full()
                .flex_row()
                .items_center()
                .pl(px(18.0))
                .pr(px(12.0))
                .child(icon_glyph(icon, 20, palette.ink))
                .child(
                    text(label)
                        .ml(px(24.0))
                        .text_size(px(14.0))
                        .text_color(palette.ink),
                )
        })
    });
    fluent_button_with(
        Prop::bind(move || Some(SharedString::from(label))),
        ButtonAppearance::Subtle,
        false,
        move || page.set(SharedString::from(format!("{label} Page"))),
        face,
    )
    .w_full()
    .h(px(40.0))
}

fn pane(
    palette: Palette,
    page: Signal<SharedString>,
    is_open: Signal<bool>,
    mode: Signal<SplitViewDisplayMode>,
    placement: Signal<SplitViewPanePlacement>,
) -> impl IntoElement {
    let mut list = view().w_full().flex_col().mt(px(12.0));
    for (label, icon) in NAV_LINKS {
        list = list.child(nav_item(label, icon, page, is_open, mode, placement));
    }
    view()
        .size_full()
        .flex_col()
        .child(
            text("PANE CONTENT")
                .ml(px(60.0))
                .mt(px(12.0))
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.ink),
        )
        .child(list)
}

fn content(palette: Palette, page: Signal<SharedString>) -> impl IntoElement {
    view()
        .size_full()
        .flex_col()
        .bg(palette.canvas)
        .child(
            text("SPLITVIEW CONTENT")
                .ml(px(12.0))
                .mt(px(12.0))
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(palette.ink),
        )
        .child(
            text(move || page.get())
                .ml(px(12.0))
                .mt(px(12.0))
                .text_size(px(14.0))
                .text_color(palette.ink),
        )
}

fn example() -> impl IntoElement {
    let palette = FluentTheme::current().palette();
    let is_open = signal(false);
    let mode = signal(SplitViewDisplayMode::CompactInline);
    let placement = signal(SplitViewPanePlacement::Left);
    let open_length = signal(256.0_f64);
    let compact_length = signal(48.0_f64);
    let background = signal(SharedString::from(PANE_BACKGROUND_DEFAULT));
    let page = signal(SharedString::from(""));
    let toggle = element_ref();

    let settings = SplitViewSettings::new()
        .display_mode(mode)
        .pane_placement(placement)
        .open_pane_length(computed(move || open_length.get() as f32))
        .compact_pane_length(computed(move || compact_length.get() as f32))
        .pane_background(computed(move || pane_background(background.get().as_ref())))
        .focus_return(Some(toggle));

    let sample = view()
        .relative()
        .w_full()
        .h(px(300.0))
        .overflow_hidden()
        .bg(palette.canvas)
        .role(AccessibilityRole::Group)
        .label("SplitView sample")
        .child(fluent_split_view(
            is_open,
            settings,
            move |next| is_open.set(next),
            pane(palette, page, is_open, mode, placement),
            content(palette, page),
        ));

    let display = view()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .p(px(12.0))
        .bg(palette.canvas)
        .child(sample);

    let options_background = if palette.high_contrast {
        palette.surface
    } else {
        OPTIONS_BACKGROUND
    };
    let options_divider = if palette.high_contrast {
        palette.border
    } else {
        OPTIONS_DIVIDER
    };
    let mode_items = vec![
        SelectItem::new("Inline", "Inline"),
        SelectItem::new("CompactInline", "CompactInline"),
        SelectItem::new("Overlay", "Overlay"),
        SelectItem::new("CompactOverlay", "CompactOverlay"),
    ];
    let background_items = vec![
        SelectItem::new(PANE_BACKGROUND_DEFAULT, PANE_BACKGROUND_DEFAULT),
        SelectItem::new("Red", "Red"),
        SelectItem::new("Blue", "Blue"),
        SelectItem::new("Green", "Green"),
    ];
    let options = view()
        .flex_none()
        .w(px(228.0))
        .h_full()
        .flex_col()
        .items_start()
        .px(px(16.0))
        .py(px(16.0))
        .bg(options_background)
        .border_l_1()
        .border_color(options_divider)
        .child(
            fluent_toggle_button("IsPaneOpen", is_open, false, move |next| is_open.set(next))
                .element_ref(&toggle),
        )
        .child(view().mt(px(12.0)).child(fluent_toggle_switch_with_content(
            "Placement",
            Some(SharedString::from("Right")),
            Some(SharedString::from("Left")),
            computed(move || placement.get() == SplitViewPanePlacement::Right),
            false,
            move |on| {
                placement.set(if on {
                    SplitViewPanePlacement::Right
                } else {
                    SplitViewPanePlacement::Left
                });
            },
        )))
        .child(view().w(px(196.0)).mt(px(4.0)).child(fluent_combo_box(
            "DisplayMode",
            "Pick a display mode",
            mode_items,
            computed(move || Some(SharedString::from(mode_key(mode.get())))),
            false,
            move |value| mode.set(mode_value(value.as_ref())),
        )))
        .child(view().w(px(196.0)).mt(px(12.0)).child(fluent_combo_box(
            "PaneBackground",
            "Pick a pane background",
            background_items,
            computed(move || Some(background.get())),
            false,
            move |value| background.set(value),
        )))
        .child(view().w(px(196.0)).mt(px(12.0)).child(fluent_slider(
            "OpenPaneLength",
            open_length,
            SliderSettings::new().range(128.0, 500.0).step(8.0),
            move |value| open_length.set(value),
        )))
        .child(view().w(px(196.0)).child(fluent_slider(
            "CompactPaneLength",
            compact_length,
            SliderSettings::new().range(24.0, 128.0).step(8.0),
            move |value| compact_length.set(value),
        )));

    view()
        .size_full()
        .flex_row()
        .overflow_hidden()
        .bg(palette.canvas)
        .child(display)
        .child(options)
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
            size: (736, 392),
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
        AccessibilityValue, ApproxTextEngine, Checked, Core, EventKind, EventPayload, MountItem,
        Points, Size,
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
        roles: HashMap<u32, AccessibilityRole>,
        states: HashMap<u32, AccessibilityState>,
        values: HashMap<u32, Option<AccessibilityValue>>,
    }

    impl Tree {
        fn apply(&mut self, items: &[MountItem]) {
            for item in items {
                match item {
                    MountItem::ViewProps { id, props } => {
                        self.labels
                            .insert(*id, props.accessibility.label.as_deref().map(str::to_owned));
                        self.roles.insert(*id, props.accessibility.role);
                        self.states.insert(*id, props.accessibility.state.clone());
                        self.values.insert(*id, props.accessibility.value.clone());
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
                        self.roles.remove(id);
                        self.states.remove(id);
                        self.values.remove(id);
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

        fn role(&self, label: &str) -> Option<AccessibilityRole> {
            self.by_label(label)
                .and_then(|id| self.roles.get(&id).copied())
        }

        fn checked(&self, label: &str) -> Option<Checked> {
            self.by_label(label)
                .and_then(|id| self.states.get(&id))
                .and_then(|state| state.checked.or(state.pressed))
        }

        fn value(&self, label: &str) -> Option<f32> {
            self.by_label(label)
                .and_then(|id| self.values.get(&id))
                .and_then(|value| value.as_ref())
                .and_then(|value| value.now)
        }

        fn selected_text(&self, label: &str) -> Option<String> {
            let id = self.by_label(label)?;
            self.values
                .get(&id)
                .and_then(|value| value.as_ref())
                .and_then(|value| value.text.as_deref().map(str::to_owned))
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

    fn toggle(core: &mut Core<ApproxTextEngine>, tree: &mut Tree, label: &str) {
        press(core, tree, label);
    }

    fn choose(core: &mut Core<ApproxTextEngine>, tree: &mut Tree, header: &str, item: &str) {
        let id = tree
            .by_label(header)
            .unwrap_or_else(|| panic!("no {header}"));
        assert!(core.component_event(id, EventKind::Press, &EventPayload::None));
        settle(core, tree);
        let option = tree
            .by_label(item)
            .unwrap_or_else(|| panic!("no option {item}"));
        assert!(core.component_event(option, EventKind::Press, &EventPayload::None));
        settle(core, tree);
    }

    #[test]
    fn gallery_sample_gallery_layout_and_controls() {
        let mut core = Core::new(
            ApproxTextEngine,
            Size {
                width: Points(760.),
                height: Points(480.),
            },
        );
        let mut tree = Tree::default();
        core.mount_root(&Root::new::<GallerySample>(|| ()));
        settle(&mut core, &mut tree);
        assert!(tree.has_text("PANE CONTENT"));
        assert!(tree.has_text("SPLITVIEW CONTENT"));
        assert_eq!(
            tree.role("SplitView sample"),
            Some(AccessibilityRole::Group)
        );
        for control in [
            "IsPaneOpen",
            "Placement",
            "DisplayMode",
            "PaneBackground",
            "OpenPaneLength",
            "CompactPaneLength",
        ] {
            assert!(tree.by_label(control).is_some(), "missing {control}");
        }
        for (label, _) in NAV_LINKS {
            assert!(tree.by_label(label).is_some(), "missing {label}");
        }
        assert_eq!(tree.checked("IsPaneOpen"), Some(Checked::False));
        assert_eq!(tree.checked("Placement"), Some(Checked::False));
        assert_eq!(tree.value("OpenPaneLength"), Some(256.0));
        assert_eq!(tree.value("CompactPaneLength"), Some(48.0));
        assert_eq!(
            tree.selected_text("DisplayMode").as_deref(),
            Some("CompactInline")
        );
        assert_eq!(
            tree.selected_text("PaneBackground").as_deref(),
            Some(PANE_BACKGROUND_DEFAULT)
        );

        // IsPaneOpen opens the compact inline pane; the nav items set the page.
        toggle(&mut core, &mut tree, "IsPaneOpen");
        assert_eq!(tree.checked("IsPaneOpen"), Some(Checked::True));
        press(&mut core, &mut tree, "People");
        assert!(tree.has_text("People Page"));
        press(&mut core, &mut tree, "Globe");
        assert!(tree.has_text("Globe Page"));
        toggle(&mut core, &mut tree, "IsPaneOpen");
        assert_eq!(tree.checked("IsPaneOpen"), Some(Checked::False));

        // Placement flips the pane side.
        toggle(&mut core, &mut tree, "Placement");
        assert_eq!(tree.checked("Placement"), Some(Checked::True));

        // The two ComboBoxes pick another display mode and background.
        choose(&mut core, &mut tree, "DisplayMode", "Overlay");
        assert_eq!(
            tree.selected_text("DisplayMode").as_deref(),
            Some("Overlay")
        );
        choose(&mut core, &mut tree, "PaneBackground", "Red");
        assert_eq!(tree.selected_text("PaneBackground").as_deref(), Some("Red"));
    }
}
