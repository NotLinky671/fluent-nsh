use super::*;
use nsh_core::{
    ApproxTextEngine, Command, Core, EventKind, EventMask, EventPayload, MountItem, PayloadValue,
    Points, ROOT_ID, Size,
    animation::{Driver, sample_driver},
    element::{JsEvent, Root},
};
use std::collections::HashMap;

const MODES: [PopupPlacementMode; 12] = [
    PopupPlacementMode::Top,
    PopupPlacementMode::Bottom,
    PopupPlacementMode::Left,
    PopupPlacementMode::Right,
    PopupPlacementMode::TopEdgeAlignedLeft,
    PopupPlacementMode::TopEdgeAlignedRight,
    PopupPlacementMode::BottomEdgeAlignedLeft,
    PopupPlacementMode::BottomEdgeAlignedRight,
    PopupPlacementMode::LeftEdgeAlignedTop,
    PopupPlacementMode::LeftEdgeAlignedBottom,
    PopupPlacementMode::RightEdgeAlignedTop,
    PopupPlacementMode::RightEdgeAlignedBottom,
];

/// The committed tree state accumulated across incremental batches.
#[derive(Default)]
struct Tree {
    labels: HashMap<u32, Option<String>>,
    texts: HashMap<u32, String>,
    events: HashMap<u32, EventMask>,
    focus_commands: Vec<u32>,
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
                MountItem::Events { id, events } => {
                    self.events.insert(*id, *events);
                }
                MountItem::Command {
                    id,
                    command: Command::Focus,
                } => {
                    self.focus_commands.push(*id);
                }
                MountItem::Delete { id } => {
                    self.labels.remove(id);
                    self.texts.remove(id);
                    self.events.remove(id);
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

    /// Nodes listening to presses, in id order.
    fn pressables(&self) -> Vec<u32> {
        let mut ids: Vec<_> = self
            .events
            .iter()
            .filter(|(_, events)| events.contains(EventKind::Press))
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        ids
    }
}

fn commit(core: &mut Core<ApproxTextEngine>, tree: &mut Tree) {
    if let Some(batch) = core.commit() {
        tree.apply(&batch.items);
    }
}

/// The engine hands the core's queued events back to it as component events.
fn pump(core: &mut Core<ApproxTextEngine>) {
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
}

/// Commits, hands queued events back and commits again until the tree settles.
fn settle(core: &mut Core<ApproxTextEngine>, tree: &mut Tree) {
    for _ in 0..6 {
        pump(core);
        commit(core, tree);
    }
}

fn test_core() -> Core<ApproxTextEngine> {
    Core::new(
        ApproxTextEngine,
        Size {
            width: Points(420.),
            height: Points(520.),
        },
    )
}

fn escape(core: &mut Core<ApproxTextEngine>) -> bool {
    core.component_event(
        ROOT_ID,
        EventKind::KeyCommand,
        &EventPayload::Value(PayloadValue::Number(
            nsh_core::keymap::OVERLAY_ESCAPE as f64,
        )),
    )
}

#[test]
fn defaults_follow_winui() {
    let runtime = nsh_core::element::Runtime::default();
    let _entered = runtime.enter();
    let settings = PopupSettings::default();
    assert_eq!(settings.placement_target.get(), None);
    assert_eq!(settings.desired_placement.get(), PopupPlacementMode::Auto);
    assert_eq!(settings.horizontal_offset.get(), 0.0);
    assert_eq!(settings.vertical_offset.get(), 0.0);
    assert!(!settings.light_dismiss.get());
    assert_eq!(
        settings.light_dismiss_overlay.get(),
        LightDismissOverlayMode::Auto
    );
    assert_eq!(settings.transition.get(), None);
    assert_eq!(settings.focus_return.get(), None);
    assert_eq!(PopupPlacementMode::default(), PopupPlacementMode::Auto);
    assert_eq!(
        LightDismissOverlayMode::default(),
        LightDismissOverlayMode::Auto
    );
    let transition = PopupThemeTransition::new();
    assert_eq!(transition.from_horizontal_offset.get(), 0.0);
    assert_eq!(transition.from_vertical_offset.get(), 0.0);
    let slide = PopupThemeTransition::new()
        .from_horizontal_offset(12.0)
        .from_vertical_offset(-50.0);
    assert_eq!(slide.from_horizontal_offset.get(), 12.0);
    assert_eq!(slide.from_vertical_offset.get(), -50.0);
}

#[test]
fn placement_modes_map_to_physical_sides_and_justification() {
    use Justification as J;
    use MajorSide as M;
    use PopupPlacementMode::*;

    assert_eq!(major_side(Auto, false), None);
    assert_eq!(major_side(Auto, true), None);
    for rtl in [false, true] {
        assert_eq!(major_side(Top, rtl), Some(M::Top));
        assert_eq!(major_side(Bottom, rtl), Some(M::Bottom));
        assert_eq!(
            major_side(Left, rtl),
            Some(if rtl { M::Right } else { M::Left })
        );
        assert_eq!(
            major_side(Right, rtl),
            Some(if rtl { M::Left } else { M::Right })
        );
        assert_eq!(
            major_side(TopEdgeAlignedLeft, rtl),
            Some(M::Top),
            "edge-aligned modes keep their physical major side"
        );
        assert_eq!(major_side(BottomEdgeAlignedRight, rtl), Some(M::Bottom));
    }

    // WinUI's GetJustificationFromPlacement: centered on the opposite axis,
    // edge-aligned logical Left/Right above or below (mirrored in RTL), and
    // Top/Bottom beside the target (not mirrored).
    assert_eq!(justification(Top, false), J::HorizontalCenter);
    assert_eq!(justification(Bottom, false), J::HorizontalCenter);
    assert_eq!(justification(Left, false), J::VerticalCenter);
    assert_eq!(justification(Right, false), J::VerticalCenter);
    assert_eq!(justification(TopEdgeAlignedLeft, false), J::Left);
    assert_eq!(justification(TopEdgeAlignedLeft, true), J::Right);
    assert_eq!(justification(TopEdgeAlignedRight, false), J::Right);
    assert_eq!(justification(TopEdgeAlignedRight, true), J::Left);
    assert_eq!(justification(BottomEdgeAlignedLeft, false), J::Left);
    assert_eq!(justification(BottomEdgeAlignedRight, true), J::Left);
    assert_eq!(justification(LeftEdgeAlignedTop, false), J::Top);
    assert_eq!(justification(LeftEdgeAlignedTop, true), J::Top);
    assert_eq!(justification(RightEdgeAlignedBottom, false), J::Bottom);
    assert_eq!(justification(RightEdgeAlignedBottom, true), J::Bottom);

    // GetPlacementFromMajorPlacementAndJustification is the inverse for every
    // placement, in both directions.
    for rtl in [false, true] {
        for mode in MODES {
            let side = major_side(mode, rtl).expect("side");
            let align = justification(mode, rtl);
            assert_eq!(placement_from(side, align, rtl), mode, "{mode:?} rtl={rtl}");
        }
    }
}

#[test]
fn place_popup_places_all_modes_around_the_target() {
    use PopupPlacementMode::*;
    let root = (400.0, 300.0);
    let target = Some((150.0, 120.0, 60.0, 40.0));
    let child = (120.0, 80.0);
    let place = |mode, rtl| place_popup(mode, rtl, target, (0.0, 0.0), child, root, (0.0, 0.0));

    let expected_ltr = [
        (Top, 120.0, 40.0),
        (Bottom, 120.0, 160.0),
        (Left, 30.0, 100.0),
        (Right, 210.0, 100.0),
        (TopEdgeAlignedLeft, 150.0, 40.0),
        (TopEdgeAlignedRight, 90.0, 40.0),
        (BottomEdgeAlignedLeft, 150.0, 160.0),
        (BottomEdgeAlignedRight, 90.0, 160.0),
        (LeftEdgeAlignedTop, 30.0, 120.0),
        (LeftEdgeAlignedBottom, 30.0, 80.0),
        (RightEdgeAlignedTop, 210.0, 120.0),
        (RightEdgeAlignedBottom, 210.0, 80.0),
    ];
    for (mode, x, y) in expected_ltr {
        let result = place(mode, false);
        assert_eq!((result.x, result.y), (x, y), "{mode:?}");
        assert_eq!(result.actual, mode, "{mode:?}");
    }

    // In RTL, Left/Right and the logical Left/Right justifications mirror
    // physically; the reported ActualPlacement keeps the logical mode.
    let expected_rtl = [
        (Top, 120.0, 40.0),
        (Bottom, 120.0, 160.0),
        (Left, 210.0, 100.0),
        (Right, 30.0, 100.0),
        (TopEdgeAlignedLeft, 90.0, 40.0),
        (TopEdgeAlignedRight, 150.0, 40.0),
        (BottomEdgeAlignedLeft, 90.0, 160.0),
        (BottomEdgeAlignedRight, 150.0, 160.0),
        (LeftEdgeAlignedTop, 210.0, 120.0),
        (LeftEdgeAlignedBottom, 210.0, 80.0),
        (RightEdgeAlignedTop, 30.0, 120.0),
        (RightEdgeAlignedBottom, 30.0, 80.0),
    ];
    for (mode, x, y) in expected_rtl {
        let result = place(mode, true);
        assert_eq!((result.x, result.y), (x, y), "{mode:?} rtl");
        assert_eq!(result.actual, mode, "{mode:?} rtl");
    }
}

#[test]
fn place_popup_flips_sides_and_justification_out_of_bounds() {
    use PopupPlacementMode::*;
    let root = (400.0, 300.0);
    let child = (120.0, 80.0);
    let place = |mode, target, rtl| {
        place_popup(mode, rtl, Some(target), (0.0, 0.0), child, root, (0.0, 0.0))
    };

    // Below the target but out of room at the bottom: flips above, keeping
    // the left alignment.
    let low = (100.0, 250.0, 50.0, 40.0);
    let result = place(BottomEdgeAlignedLeft, low, false);
    assert_eq!((result.x, result.y), (100.0, 170.0));
    assert_eq!(result.actual, TopEdgeAlignedLeft);

    // Above the target but out of room at the top: flips below.
    let high = (100.0, 10.0, 50.0, 40.0);
    let result = place(Top, high, false);
    assert_eq!((result.x, result.y), (65.0, 50.0));
    assert_eq!(result.actual, Bottom);

    // Right of the target but out of room at the right: flips left.
    let right = (330.0, 100.0, 50.0, 40.0);
    let result = place(Right, right, false);
    assert_eq!((result.x, result.y), (210.0, 80.0));
    assert_eq!(result.actual, Left);

    // Left of the target but out of room at the left: flips right in LTR;
    // in RTL the physical side is already the right, so it stays.
    let left = (10.0, 100.0, 40.0, 40.0);
    let result = place(LeftEdgeAlignedTop, left, false);
    assert_eq!((result.x, result.y), (50.0, 100.0));
    assert_eq!(result.actual, RightEdgeAlignedTop);
    let result = place(LeftEdgeAlignedTop, left, true);
    assert_eq!((result.x, result.y), (50.0, 100.0));
    assert_eq!(result.actual, LeftEdgeAlignedTop);

    // Justification flips along the cross axis even when the major side fits:
    // TopEdgeAlignedRight's right edge would leave the left side of the root.
    let corner = (10.0, 100.0, 50.0, 40.0);
    let result = place(TopEdgeAlignedRight, corner, false);
    assert_eq!((result.x, result.y), (10.0, 20.0));
    assert_eq!(result.actual, TopEdgeAlignedLeft);

    // Both axes flip in one pass: below-right of the target with no room
    // below or to the right.
    let corner = (350.0, 250.0, 50.0, 40.0);
    let result = place(BottomEdgeAlignedLeft, corner, false);
    assert_eq!((result.x, result.y), (280.0, 170.0));
    assert_eq!(result.actual, TopEdgeAlignedRight);

    // Room on all sides: the requested side is kept.
    let middle = (150.0, 120.0, 60.0, 40.0);
    for mode in MODES {
        let result = place(mode, middle, false);
        assert_eq!(result.actual, mode, "{mode:?}");
    }
}

#[test]
fn place_popup_adds_offsets_after_the_flip() {
    use PopupPlacementMode::*;
    let root = (400.0, 300.0);
    let child = (120.0, 80.0);
    let low = Some((100.0, 250.0, 50.0, 40.0));

    // The flip uses the un-offset position: offsets are added at arrange
    // time, after the flip, so they can push the popup past the root edge
    // without flipping it back.
    let result = place_popup(
        BottomEdgeAlignedLeft,
        false,
        low,
        (0.0, 0.0),
        child,
        root,
        (200.0, -10.0),
    );
    assert_eq!((result.x, result.y), (300.0, 160.0));
    assert_eq!(result.actual, TopEdgeAlignedLeft);

    // A negative offset does not avoid the flip either.
    let result = place_popup(
        BottomEdgeAlignedLeft,
        false,
        low,
        (0.0, 0.0),
        child,
        root,
        (0.0, -100.0),
    );
    assert_eq!((result.x, result.y), (100.0, 70.0));
    assert_eq!(result.actual, TopEdgeAlignedLeft);

    // Auto: the layout position plus offsets, with no placement calculation
    // even when a target is given, and no flip out of bounds.
    let result = place_popup(
        Auto,
        false,
        Some((300.0, 250.0, 50.0, 40.0)),
        (40.0, 30.0),
        child,
        root,
        (200.0, 0.0),
    );
    assert_eq!((result.x, result.y), (240.0, 30.0));
    assert_eq!(result.actual, Auto);

    // No target: layout position plus offsets, actual stays the requested
    // placement (WinUI sets ActualPlacement to DesiredPlacement without a
    // calculation).
    let result = place_popup(
        BottomEdgeAlignedLeft,
        false,
        None,
        (40.0, 30.0),
        child,
        root,
        (200.0, 5.0),
    );
    assert_eq!((result.x, result.y), (240.0, 35.0));
    assert_eq!(result.actual, BottomEdgeAlignedLeft);

    // A child with no size skips the calculation, as WinUI does.
    let result = place_popup(
        BottomEdgeAlignedLeft,
        false,
        low,
        (40.0, 30.0),
        (0.0, 0.0),
        root,
        (200.0, 5.0),
    );
    assert_eq!((result.x, result.y), (240.0, 35.0));
    assert_eq!(result.actual, BottomEdgeAlignedLeft);
}

#[test]
fn overlay_fill_matches_popup_light_dismiss_overlay_background() {
    let runtime = nsh_core::element::Runtime::default();
    let _entered = runtime.enter();
    let p = Palette::STANDARD;
    let smoke = overlay_fill(p, LightDismissOverlayMode::On);
    assert_eq!(smoke.light, shade(77.0 / 255.0));
    assert_eq!(smoke.dark, shade(77.0 / 255.0));
    // `to_hex` is #RRGGBBAA: #4D000000 is black at 30.2%.
    assert_eq!(smoke.light.to_hex(), "#0000004D");
    assert_eq!(smoke.dark.to_hex(), "#0000004D");
    // Auto is Off on the desktops; Off is always transparent.
    assert_eq!(
        overlay_fill(p, LightDismissOverlayMode::Auto),
        AdaptiveColor::TRANSPARENT
    );
    assert_eq!(
        overlay_fill(p, LightDismissOverlayMode::Off),
        AdaptiveColor::TRANSPARENT
    );
    let hc = FluentTheme::system().with_high_contrast_preview().palette();
    assert_eq!(
        overlay_fill(hc, LightDismissOverlayMode::On),
        hc.surface,
        "high contrast uses the system window color"
    );
}

#[component]
fn Controlled() -> impl IntoElement {
    let open = signal(false);
    let requests = signal(0);
    let opened = signal(0);
    let closed = signal(0);
    let controlled: Prop<Option<bool>> = computed(move || Some(open.get())).into();
    view()
        .child(text(move || {
            SharedString::from(format!(
                "open={} requests={} opened={} closed={}",
                open.get(),
                requests.get(),
                opened.get(),
                closed.get()
            ))
        }))
        .child(
            nsh_base::button()
                .accessibility_label("Toggle")
                .on_press(move || open.update(|v| *v = !*v)),
        )
        .child(fluent_popup_with_events(
            controlled,
            false,
            move |next| {
                requests.update(|n| *n += 1);
                open.set(next);
            },
            PopupSettings::new().light_dismiss(true),
            PopupEvents::new()
                .opened(move || opened.update(|n| *n += 1))
                .closed(move || closed.update(|n| *n += 1)),
            move || {
                view()
                    .child(text("Popup body"))
                    .child(
                        nsh_base::button()
                            .accessibility_label("Close")
                            .on_press(move || open.set(false)),
                    )
                    .into_element()
            },
        ))
}

#[test]
fn opens_closes_and_reports_opened_and_closed_events() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Controlled>(|| ()));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("open=false requests=0 opened=0 closed=0"));
    assert!(!tree.has_text("Popup body"));

    let toggle = tree.by_label("Toggle").expect("toggle button");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("open=true requests=0 opened=1 closed=0"));
    assert!(tree.has_text("Popup body"));

    let close = tree.by_label("Close").expect("close button");
    assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("open=false requests=0 opened=1 closed=1"));
    assert!(!tree.has_text("Popup body"));

    // Opening again counts a second Opened, not a Closed.
    let toggle = tree.by_label("Toggle").expect("toggle button");
    core.component_event(toggle, EventKind::Press, &EventPayload::None);
    settle(&mut core, &mut tree);
    assert!(tree.has_text("open=true requests=0 opened=2 closed=1"));
    assert!(tree.has_text("Popup body"));
}

#[component]
fn LightDismiss() -> impl IntoElement {
    let requests = signal(0);
    let last = signal(SharedString::from("none"));
    view()
        .child(text(move || {
            SharedString::from(format!("requests={} last={}", requests.get(), last.get()))
        }))
        .child(fluent_popup_with_open(
            None::<bool>,
            true,
            move |next| {
                requests.update(|n| *n += 1);
                last.set(SharedString::from(if next { "open" } else { "close" }));
            },
            PopupSettings::new().light_dismiss(true),
            || view().child(text("Popup body")).into_element(),
        ))
}

#[test]
fn light_dismiss_press_outside_closes_without_click_through() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<LightDismiss>(|| ()));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    // Only the backdrop takes presses: the popup content is text alone.
    let pressables = tree.pressables();
    assert_eq!(pressables.len(), 1, "backdrop: {pressables:?}");
    let backdrop = pressables[0];
    assert!(core.component_event(backdrop, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("requests=1 last=close"));
    assert!(!tree.has_text("Popup body"));
}

#[test]
fn light_dismiss_escape_closes_the_popup() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<LightDismiss>(|| ()));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    assert!(escape(&mut core));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("requests=1 last=close"));
    assert!(!tree.has_text("Popup body"));
}

#[component]
fn Persistent() -> impl IntoElement {
    let requests = signal(0);
    view()
        .child(text(move || {
            SharedString::from(format!("requests={}", requests.get()))
        }))
        .child(fluent_popup_with_open(
            None::<bool>,
            true,
            move |_| requests.update(|n| *n += 1),
            PopupSettings::new(),
            || view().child(text("Popup body")).into_element(),
        ))
}

#[test]
fn without_light_dismiss_there_is_no_backdrop_or_escape_handling() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Persistent>(|| ()));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    assert!(tree.pressables().is_empty());
    // Escape is not bound to the popup without light dismiss.
    escape(&mut core);
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    assert!(tree.has_text("requests=0"));
}

#[component]
fn Focusable() -> impl IntoElement {
    let open = signal(false);
    let placement = signal(SharedString::from("none"));
    let trigger = element_ref();
    let controlled: Prop<Option<bool>> = computed(move || Some(open.get())).into();
    view()
        .child(text(move || {
            SharedString::from(format!("placement={}", placement.get()))
        }))
        .child(
            nsh_base::button()
                .element_ref(&trigger)
                .accessibility_label("Open")
                .on_press(move || open.set(true)),
        )
        .child(fluent_popup_with_events(
            controlled,
            false,
            move |next| open.set(next),
            PopupSettings::new()
                .placement_target(Some(trigger))
                .desired_placement(PopupPlacementMode::BottomEdgeAlignedLeft)
                .light_dismiss(true),
            PopupEvents::new().actual_placement_changed(move |mode| {
                placement.set(SharedString::from(format!("{mode:?}")));
            }),
            || view().child(text("Popup body")).into_element(),
        ))
}

#[test]
fn light_dismiss_focus_moves_into_the_popup_and_returns() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Focusable>(|| ()));
    settle(&mut core, &mut tree);
    let open = tree.by_label("Open").expect("open button");
    tree.focus_commands.clear();
    assert!(core.component_event(open, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    assert!(
        tree.focus_commands.iter().any(|id| *id != open),
        "focus moved into the popup: {:?}",
        tree.focus_commands
    );

    tree.focus_commands.clear();
    assert!(escape(&mut core));
    settle(&mut core, &mut tree);
    assert!(!tree.has_text("Popup body"));
    assert!(
        tree.focus_commands.contains(&open),
        "focus returned to the placement target: {:?}",
        tree.focus_commands
    );
}

#[test]
fn actual_placement_reports_the_placed_side() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Focusable>(|| ()));
    settle(&mut core, &mut tree);
    let open = tree.by_label("Open").expect("open button");
    core.component_event(open, EventKind::Press, &EventPayload::None);
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    assert!(
        tree.has_text("placement=BottomEdgeAlignedLeft"),
        "texts: {:?}",
        tree.texts
    );
}

#[component]
fn ReopenOnClose() -> impl IntoElement {
    let open = signal(true);
    let opened = signal(0);
    let closed = signal(0);
    let controlled: Prop<Option<bool>> = computed(move || Some(open.get())).into();
    view()
        .child(text(move || {
            SharedString::from(format!(
                "open={} opened={} closed={}",
                open.get(),
                opened.get(),
                closed.get()
            ))
        }))
        .child(fluent_popup_with_events(
            controlled,
            false,
            move |next| open.set(next),
            PopupSettings::new().light_dismiss(true),
            PopupEvents::new()
                .opened(move || opened.update(|n| *n += 1))
                .closed(move || {
                    closed.update(|n| *n += 1);
                    open.set(true);
                }),
            || view().child(text("Popup body")).into_element(),
        ))
}

#[test]
fn reopening_in_closed_keeps_an_instant_popup_mounted() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ReopenOnClose>(|| ()));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    assert!(tree.has_text("open=true opened=1 closed=0"));

    assert!(escape(&mut core));
    settle(&mut core, &mut tree);
    assert!(
        tree.has_text("open=true opened=2 closed=1"),
        "texts: {:?}",
        tree.texts
    );
    assert!(
        tree.has_text("Popup body"),
        "the queued unmount must not hide the reopened popup"
    );
}

#[component]
fn ReopenOnCloseFocus() -> impl IntoElement {
    let open = signal(false);
    let closed = signal(0);
    let trigger = element_ref();
    let controlled: Prop<Option<bool>> = computed(move || Some(open.get())).into();
    view()
        .child(text(move || {
            SharedString::from(format!("closed={}", closed.get()))
        }))
        .child(
            nsh_base::button()
                .element_ref(&trigger)
                .accessibility_label("Open")
                .on_press(move || open.set(true)),
        )
        .child(fluent_popup_with_events(
            controlled,
            false,
            move |next| open.set(next),
            PopupSettings::new()
                .placement_target(Some(trigger))
                .desired_placement(PopupPlacementMode::BottomEdgeAlignedLeft)
                .light_dismiss(true),
            PopupEvents::new().closed(move || {
                let count = closed.get_untracked() + 1;
                closed.set(count);
                if count == 1 {
                    open.set(true);
                }
            }),
            || view().child(text("Popup body")).into_element(),
        ))
}

#[test]
fn reopening_in_closed_keeps_focus_for_the_next_close() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ReopenOnCloseFocus>(|| ()));
    settle(&mut core, &mut tree);
    let open = tree.by_label("Open").expect("open button");
    assert!(core.component_event(open, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    assert!(tree.has_text("closed=0"));

    // Closing reopens immediately: the stale close keeps its hands off the
    // reopened popup's focus.
    tree.focus_commands.clear();
    assert!(escape(&mut core));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    assert!(tree.has_text("closed=1"));
    assert!(
        !tree.focus_commands.contains(&open),
        "the stale close returned focus to the trigger: {:?}",
        tree.focus_commands
    );
    assert!(
        !tree.focus_commands.is_empty(),
        "focus moved into the reopened popup"
    );

    // The second close is final and returns focus to the trigger.
    tree.focus_commands.clear();
    assert!(escape(&mut core));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("closed=2"));
    assert!(!tree.has_text("Popup body"));
    assert!(
        tree.focus_commands.contains(&open),
        "focus returned to the trigger: {:?}",
        tree.focus_commands
    );
}

#[test]
fn motion_follows_popup_theme_transition() {
    assert_eq!(SHOW_TRANSLATE_MS, 367.0);
    assert_eq!(SHOW_OPACITY_MS, 83.0);
    assert_eq!(SHOW_OPACITY_DELAY_MS, 83);
    assert_eq!(HIDE_OPACITY_MS, 83.0);
    // The slide starts at the transition's offset and reaches zero over 367 ms.
    let slide = sample_driver(
        Driver::Timing {
            to: 0.0,
            duration_ms: SHOW_TRANSLATE_MS,
            easing: SHOW_CURVE,
            delay_ms: 0.0,
            frame_rate: None,
        },
        50.0,
        0.01,
        60,
    );
    assert_eq!(slide[0], 50.0);
    assert_eq!(*slide.last().unwrap(), 0.0);
    assert!(slide.windows(2).all(|w| w[1] <= w[0]));
    // The curve starts fast: at 100 ms it is already past halfway.
    assert!(slide[10] < 25.0, "100 ms: {}", slide[10]);
    // Opacity holds at zero for the first 83 ms, then reaches one 83 ms later.
    let fade = sample_driver(
        Driver::Timing {
            to: 1.0,
            duration_ms: SHOW_OPACITY_MS,
            easing: Easing::Linear,
            delay_ms: SHOW_OPACITY_DELAY_MS as f32,
            frame_rate: None,
        },
        0.0,
        0.01,
        40,
    );
    assert_eq!(fade[0], 0.0);
    assert_eq!(fade[8], 0.0);
    assert!(fade[9] > 0.0 && fade[9] < 0.2, "90 ms: {}", fade[9]);
    assert!((fade[16] - 0.9).abs() < 0.2, "160 ms: {}", fade[16]);
    assert_eq!(*fade.last().unwrap(), 1.0);
    // The hide storyboard holds translation at zero and fades out in 83 ms.
    let hide = sample_driver(
        Driver::Timing {
            to: 0.0,
            duration_ms: HIDE_OPACITY_MS,
            easing: Easing::Linear,
            delay_ms: 0.0,
            frame_rate: None,
        },
        1.0,
        0.01,
        20,
    );
    assert_eq!(hide[0], 1.0);
    assert_eq!(*hide.last().unwrap(), 0.0);
    assert!(hide.len() <= 10, "hide lasts 83 ms: {} samples", hide.len());
}

#[component]
fn Reduced() -> impl IntoElement {
    provide_context(FluentTheme::system().with_reduced_motion());
    let requests = signal(0);
    view()
        .child(text(move || {
            SharedString::from(format!("requests={}", requests.get()))
        }))
        .child(fluent_popup_with_open(
            None::<bool>,
            true,
            move |next| requests.update(|n| *n += 1),
            PopupSettings::new().light_dismiss(true).transition(Some(
                PopupThemeTransition::new().from_vertical_offset(-50.0),
            )),
            || view().child(text("Popup body")).into_element(),
        ))
}

#[test]
fn reduced_motion_closes_immediately() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Reduced>(|| ()));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    assert!(escape(&mut core));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("requests=1"));
    assert!(!tree.has_text("Popup body"));
}

#[test]
fn transition_keeps_content_mounted_until_the_hide_ends() {
    #[component]
    fn Animated() -> impl IntoElement {
        let requests = signal(0);
        view()
            .child(text(move || {
                SharedString::from(format!("requests={}", requests.get()))
            }))
            .child(fluent_popup_with_open(
                None::<bool>,
                true,
                move |next| requests.update(|n| *n += 1),
                PopupSettings::new()
                    .light_dismiss(true)
                    .transition(Some(PopupThemeTransition::new())),
                || view().child(text("Popup body")).into_element(),
            ))
    }

    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Animated>(|| ()));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("Popup body"));
    assert!(escape(&mut core));
    settle(&mut core, &mut tree);
    // The hide transition is still playing: Closed fired at its start, while
    // the content stays mounted for the 83 ms fade.
    assert!(tree.has_text("requests=1"));
    assert!(tree.has_text("Popup body"));
}
