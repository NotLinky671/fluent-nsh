use super::*;
use crate::controls::{ButtonAppearance, fluent_button};
use nsh_core::{
    AccessibilityState, ApproxTextEngine, Core, EventKind, EventPayload, MountItem, PayloadValue,
    Points, ROOT_ID, Size,
    animation::{Driver, sample_driver},
    element::{JsEvent, Root},
};
use std::collections::HashMap;

/// The committed tree state accumulated across incremental batches.
#[derive(Default)]
struct Tree {
    labels: HashMap<u32, Option<String>>,
    state: HashMap<u32, AccessibilityState>,
    texts: HashMap<u32, String>,
}

impl Tree {
    fn apply(&mut self, items: &[MountItem]) {
        for item in items {
            match item {
                MountItem::ViewProps { id, props } => {
                    self.labels
                        .insert(*id, props.accessibility.label.as_deref().map(str::to_owned));
                    self.state.insert(*id, props.accessibility.state);
                }
                MountItem::AccessibilityLabel { id, label } => {
                    self.labels.insert(*id, label.as_deref().map(str::to_owned));
                }
                MountItem::Text { id, text, .. } => {
                    self.texts.insert(*id, text.text.clone());
                }
                MountItem::Delete { id } => {
                    self.labels.remove(id);
                    self.state.remove(id);
                    self.texts.remove(id);
                }
                _ => {}
            }
        }
    }

    fn trigger(&self) -> Option<u32> {
        self.state
            .iter()
            .find_map(|(id, state)| state.has_popup.then_some(*id))
    }

    fn by_label(&self, label: &str) -> Option<u32> {
        self.labels
            .iter()
            .find_map(|(id, current)| (current.as_deref() == Some(label)).then_some(*id))
    }

    fn has_text(&self, text: &str) -> bool {
        self.texts.values().any(|t| t == text)
    }

    fn expanded(&self, id: u32) -> Option<Option<bool>> {
        self.state.get(&id).map(|s| s.expanded)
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

fn test_core() -> Core<ApproxTextEngine> {
    Core::new(
        ApproxTextEngine,
        Size {
            width: Points(720.),
            height: Points(560.),
        },
    )
}

#[test]
fn defaults_follow_winui() {
    let runtime = nsh_core::element::Runtime::default();
    let _entered = runtime.enter();
    let settings = FlyoutSettings::default();
    assert_eq!(settings.placement.get(), FlyoutPlacementMode::Top);
    assert!(settings.animations_enabled.get());
    assert_eq!(FlyoutPlacementMode::default(), FlyoutPlacementMode::Top);
    assert_eq!(PRESENTER_MIN_WIDTH, 96.0);
    assert_eq!(PRESENTER_MAX_WIDTH, 456.0);
    assert_eq!(PRESENTER_MIN_HEIGHT, 40.0);
    assert_eq!(PRESENTER_MAX_HEIGHT, 758.0);
    assert_eq!(FLYOUT_RADIUS, 8.0);
    assert_eq!(FLYOUT_GAP, 4.0);
    assert_eq!(FLYOUT_MARGIN, 4.0);
    assert_eq!(CONTENT_PADDING_LEFT, 16.0);
    assert_eq!(CONTENT_PADDING_TOP, 15.0);
    assert_eq!(CONTENT_PADDING_RIGHT, 16.0);
    assert_eq!(CONTENT_PADDING_BOTTOM, 17.0);
}

#[test]
fn placement_modes_map_to_winui_sides_and_alignments() {
    use Align::{Center, End, Start};
    use FlyoutPlacementMode::*;
    let cases = [
        (Top, Some((Placement::Top, Center))),
        (Bottom, Some((Placement::Bottom, Center))),
        (Left, Some((Placement::Left, Center))),
        (Right, Some((Placement::Right, Center))),
        (Full, None),
        (TopEdgeAlignedLeft, Some((Placement::Top, Start))),
        (TopEdgeAlignedRight, Some((Placement::Top, End))),
        (BottomEdgeAlignedLeft, Some((Placement::Bottom, Start))),
        (BottomEdgeAlignedRight, Some((Placement::Bottom, End))),
        (LeftEdgeAlignedTop, Some((Placement::Left, Start))),
        (LeftEdgeAlignedBottom, Some((Placement::Left, End))),
        (RightEdgeAlignedTop, Some((Placement::Right, Start))),
        (RightEdgeAlignedBottom, Some((Placement::Right, End))),
    ];
    for (mode, expected) in cases {
        assert_eq!(mode.target(), expected, "{mode:?}");
    }
}

#[test]
fn entrance_offsets_follow_the_major_placement() {
    use FlyoutPlacementMode::*;
    let cases = [
        (Top, Some((SlideAxis::Y, 50.0))),
        (Bottom, Some((SlideAxis::Y, -50.0))),
        (Left, Some((SlideAxis::X, 50.0))),
        (Right, Some((SlideAxis::X, -50.0))),
        (Full, None),
        (TopEdgeAlignedLeft, Some((SlideAxis::Y, 50.0))),
        (TopEdgeAlignedRight, Some((SlideAxis::Y, 50.0))),
        (BottomEdgeAlignedLeft, Some((SlideAxis::Y, -50.0))),
        (BottomEdgeAlignedRight, Some((SlideAxis::Y, -50.0))),
        (LeftEdgeAlignedTop, Some((SlideAxis::X, 50.0))),
        (LeftEdgeAlignedBottom, Some((SlideAxis::X, 50.0))),
        (RightEdgeAlignedTop, Some((SlideAxis::X, -50.0))),
        (RightEdgeAlignedBottom, Some((SlideAxis::X, -50.0))),
    ];
    for (mode, expected) in cases {
        assert_eq!(mode.entrance_offset(), expected, "{mode:?}");
    }
    assert_eq!(offset_for(Placement::Top), (SlideAxis::Y, 50.0));
    assert_eq!(offset_for(Placement::Bottom), (SlideAxis::Y, -50.0));
    assert_eq!(offset_for(Placement::Left), (SlideAxis::X, 50.0));
    assert_eq!(offset_for(Placement::Right), (SlideAxis::X, -50.0));
}

#[test]
fn motion_follows_popup_theme_transition() {
    assert_eq!(SHOW_TRANSLATE_MS, 367.0);
    assert_eq!(SHOW_OPACITY_MS, 83.0);
    assert_eq!(SHOW_OPACITY_DELAY_MS, 83);
    assert_eq!(HIDE_OPACITY_MS, 83.0);
    assert_eq!(TRANSLATE_DISTANCE, 50.0);
    let translate = sample_driver(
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
    assert_eq!(translate[0], 50.0);
    assert_eq!(*translate.last().unwrap(), 0.0);
    assert!(translate.windows(2).all(|w| w[1] <= w[0]));
    // The curve starts fast: at 100 ms it is already past halfway.
    assert!(translate[10] < 25.0, "100 ms: {}", translate[10]);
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
fn Sample() -> impl IntoElement {
    let cart = signal(3_u32);
    let requests = signal(0_u32);
    let trigger = fluent_button("Empty cart", ButtonAppearance::Default, false, || {});
    view()
        .child(text(move || format!("Cart: {} items", cart.get())))
        .child(text(move || format!("Requests: {}", requests.get())))
        .child(fluent_flyout_with_open(
            trigger,
            move |handle| {
                let confirm = element_ref();
                handle.focus_on_open(&confirm);
                view()
                    .flex_col()
                    .gap(px(12.0))
                    .child(text("All items will be removed. Do you want to continue?"))
                    .child(
                        fluent_button(
                            "Yes, empty my cart",
                            ButtonAppearance::Default,
                            false,
                            move || {
                                cart.set(0);
                                handle.close();
                            },
                        )
                        .element_ref(&confirm),
                    )
            },
            FlyoutSettings::default(),
            None,
            false,
            move |open| {
                let _ = open;
                requests.update(|n| *n += 1);
            },
        ))
}

#[test]
fn opens_closes_and_returns_state() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Sample>(|| ()));
    commit(&mut core, &mut tree);
    let trigger_id = tree.trigger().expect("trigger");
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));
    assert!(tree.has_text("Cart: 3 items"));
    assert!(tree.has_text("Requests: 0"));
    assert!(!tree.has_text("All items will be removed. Do you want to continue?"));

    assert!(core.component_event(trigger_id, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));
    assert!(tree.has_text("Requests: 1"));
    assert!(tree.has_text("All items will be removed. Do you want to continue?"));
    let confirm = tree.by_label("Yes, empty my cart").expect("confirm button");
    assert!(core.component_event(confirm, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));
    assert!(tree.has_text("Requests: 2"));
    assert!(tree.has_text("Cart: 0 items"));

    // Escape requests closing through the overlay's cancel path.
    assert!(core.component_event(trigger_id, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));
    assert!(core.component_event(
        ROOT_ID,
        EventKind::KeyCommand,
        &EventPayload::Value(PayloadValue::Number(
            nsh_core::keymap::OVERLAY_ESCAPE as f64
        ))
    ));
    pump(&mut core);
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));
    assert!(tree.has_text("Requests: 4"));
}

#[component]
fn InitiallyOpen() -> impl IntoElement {
    fluent_flyout(
        fluent_button("Open flyout", ButtonAppearance::Default, false, || {}),
        |handle| {
            view()
                .flex_col()
                .child(text("Flyout content"))
                .child(fluent_button(
                    "Close flyout",
                    ButtonAppearance::Default,
                    false,
                    move || handle.close(),
                ))
        },
        FlyoutSettings::default(),
    )
}

#[component]
fn DefaultOpen() -> impl IntoElement {
    fluent_flyout_with_open(
        fluent_button("Open flyout", ButtonAppearance::Default, false, || {}),
        |handle| {
            view()
                .flex_col()
                .child(text("Flyout content"))
                .child(fluent_button(
                    "Close flyout",
                    ButtonAppearance::Default,
                    false,
                    move || handle.close(),
                ))
        },
        FlyoutSettings::default(),
        None,
        true,
        |_| {},
    )
}

#[test]
fn default_open_mounts_and_handle_closes() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<DefaultOpen>(|| ()));
    commit(&mut core, &mut tree);
    let trigger_id = tree.trigger().expect("trigger");
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));
    assert!(tree.has_text("Flyout content"));
    let close = tree.by_label("Close flyout").expect("close button");
    assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));
}

#[test]
fn initially_closed_is_hidden_and_toggle_works() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<InitiallyOpen>(|| ()));
    commit(&mut core, &mut tree);
    let trigger_id = tree.trigger().expect("trigger");
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));
    assert!(!tree.has_text("Flyout content"));
    assert!(core.component_event(trigger_id, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));
    assert!(tree.has_text("Flyout content"));
}

#[component]
fn Controlled() -> impl IntoElement {
    let open = signal(Some(true));
    let allow = signal(false);
    let requests = signal(0_u32);
    view()
        .child(text(move || format!("Requests: {}", requests.get())))
        .child(fluent_button(
            "Allow close",
            ButtonAppearance::Default,
            false,
            move || allow.set(true),
        ))
        .child(fluent_flyout_with_open(
            fluent_button("Controlled", ButtonAppearance::Default, false, || {}),
            |handle| {
                view()
                    .flex_col()
                    .child(text("Controlled content"))
                    .child(fluent_button(
                        "Close controlled",
                        ButtonAppearance::Default,
                        false,
                        move || handle.close(),
                    ))
            },
            FlyoutSettings::default(),
            computed(move || open.get()),
            false,
            move |next| {
                requests.update(|n| *n += 1);
                if allow.get_untracked() {
                    open.set(Some(next));
                }
            },
        ))
}

#[test]
fn controlled_open_refuses_and_then_accepts_close() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Controlled>(|| ()));
    commit(&mut core, &mut tree);
    let trigger_id = tree.trigger().expect("trigger");
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));
    assert!(tree.has_text("Controlled content"));
    assert!(tree.has_text("Requests: 0"));
    let close = tree.by_label("Close controlled").expect("close button");
    assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("Requests: 1"));
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));
    let allow = tree.by_label("Allow close").expect("allow button");
    assert!(core.component_event(allow, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    let close = tree.by_label("Close controlled").expect("close button");
    assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("Requests: 2"));
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));
}

#[component]
fn InstantClose() -> impl IntoElement {
    fluent_flyout(
        fluent_button("Instant", ButtonAppearance::Default, false, || {}),
        |handle| {
            fluent_button("Dismiss", ButtonAppearance::Default, false, move || {
                handle.close()
            })
        },
        FlyoutSettings::default().animations_enabled(false),
    )
}

#[test]
fn disabled_animations_unmount_without_a_fade() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<InstantClose>(|| ()));
    commit(&mut core, &mut tree);
    let trigger_id = tree.trigger().expect("trigger");
    assert!(core.component_event(trigger_id, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert!(tree.has_text("Dismiss"));
    let dismiss = tree.by_label("Dismiss").expect("dismiss button");
    assert!(core.component_event(dismiss, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(false)));
    assert!(!tree.has_text("Dismiss"));
}

#[test]
fn full_placement_mounts_centered_content() {
    #[component]
    fn Full() -> impl IntoElement {
        fluent_flyout(
            fluent_button("Full", ButtonAppearance::Default, false, || {}),
            |_| text("Full content"),
            FlyoutSettings::default().placement(FlyoutPlacementMode::Full),
        )
    }
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Full>(|| ()));
    commit(&mut core, &mut tree);
    let trigger_id = tree.trigger().expect("trigger");
    assert!(core.component_event(trigger_id, EventKind::Press, &EventPayload::None));
    commit(&mut core, &mut tree);
    assert_eq!(tree.expanded(trigger_id), Some(Some(true)));
    assert!(tree.has_text("Full content"));
}
