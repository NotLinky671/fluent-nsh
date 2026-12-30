use super::*;
use crate::theme::{FluentTheme, Palette};
use nsh_core::animation::{AnimationOp, Driver, Finished, sample_driver};
use nsh_core::prelude::Easing;
use nsh_core::{
    AccessibilityState, ApproxTextEngine, Color, Command, Core, EventKind, EventPayload,
    ModalAnimation, ModalConfig, MountItem, PointerEvents, Points, Size, ViewKind, ViewStyle,
    element::{JsEvent, Root, Runtime},
    geometry::Bounds,
};
use std::collections::HashMap;

#[derive(Default)]
struct Tree {
    labels: HashMap<u32, Option<String>>,
    state: HashMap<u32, AccessibilityState>,
    texts: HashMap<u32, String>,
    styles: HashMap<u32, ViewStyle>,
    pointer: HashMap<u32, PointerEvents>,
    kinds: HashMap<u32, ViewKind>,
    parents: HashMap<u32, u32>,
    children: HashMap<u32, Vec<u32>>,
    frames: HashMap<u32, Bounds<Points>>,
    bindings: HashMap<u32, Vec<(nsh_core::animation::AnimationProp, u32)>>,
    values: HashMap<u32, f32>,
    starts: Vec<(u32, u32, Driver)>,
    sets: Vec<(u32, f32)>,
    commands: Vec<(u32, Command)>,
    modals: Vec<(u32, ModalConfig)>,
}

impl Tree {
    fn apply(&mut self, items: &[MountItem]) {
        for item in items {
            match item {
                MountItem::Create { id, kind } => {
                    self.kinds.insert(*id, *kind);
                }
                MountItem::Insert {
                    parent,
                    child,
                    before: _,
                } => {
                    self.parents.insert(*child, *parent);
                    let siblings = self.children.entry(*parent).or_default();
                    if !siblings.contains(child) {
                        siblings.push(*child);
                    }
                }
                MountItem::Remove { id } => {
                    self.kinds.remove(id);
                    self.parents.remove(id);
                }
                MountItem::Delete { id } => {
                    self.labels.remove(id);
                    self.state.remove(id);
                    self.texts.remove(id);
                    self.styles.remove(id);
                    self.pointer.remove(id);
                    self.kinds.remove(id);
                    self.parents.remove(id);
                    self.children.remove(id);
                    self.frames.remove(id);
                    self.bindings.remove(id);
                }
                MountItem::ViewProps { id, props } => {
                    self.labels
                        .insert(*id, props.accessibility.label.as_deref().map(str::to_owned));
                    self.state.insert(*id, props.accessibility.state);
                    self.pointer.insert(*id, props.pointer_events);
                }
                MountItem::AccessibilityLabel { id, label } => {
                    self.labels.insert(*id, label.as_deref().map(str::to_owned));
                }
                MountItem::Text { id, text, .. } => {
                    self.texts.insert(*id, text.text.clone());
                }
                MountItem::ViewStyle { id, style } => {
                    self.styles.insert(*id, style.as_ref().clone());
                }
                MountItem::Frame { id, frame } => {
                    self.frames.insert(*id, *frame);
                }
                MountItem::AnimationBindings { id, bindings } => {
                    self.bindings.insert(*id, bindings.clone());
                }
                MountItem::Animation(AnimationOp::CreateValue { node, value }) => {
                    self.values.insert(*node, *value);
                }
                MountItem::Animation(AnimationOp::Set { node, value }) => {
                    self.values.insert(*node, *value);
                    self.sets.push((*node, *value));
                }
                MountItem::Animation(AnimationOp::Start {
                    node,
                    animation,
                    driver,
                    ..
                }) => {
                    self.starts.push((*node, *animation, *driver));
                }
                MountItem::Command { id, command } => {
                    self.commands.push((*id, command.clone()));
                }
                MountItem::ModalConfig { id, config } => {
                    self.modals.push((*id, config.clone()));
                }
                _ => {}
            }
        }
    }

    fn by_label(&self, label: &str) -> Option<u32> {
        self.labels
            .iter()
            .find_map(|(id, current)| (current.as_deref() == Some(label)).then_some(*id))
    }

    fn has_text(&self, text: &str) -> bool {
        self.texts.values().any(|t| t == text)
    }

    fn modal(&self) -> Option<u32> {
        self.kinds
            .iter()
            .find_map(|(id, kind)| (*kind == ViewKind::Modal).then_some(*id))
    }

    fn has_background_in_subtree(&self, id: u32, color: Color) -> bool {
        self.styles
            .get(&id)
            .is_some_and(|style| style.background_color == color)
            || self.children.get(&id).is_some_and(|children| {
                children
                    .iter()
                    .any(|child| self.has_background_in_subtree(*child, color))
            })
    }

    fn style(&self, id: u32) -> &ViewStyle {
        self.styles.get(&id).expect("view style")
    }

    fn timing(&self, node: u32, to: f32, duration_ms: f32) -> bool {
        self.starts.iter().any(|(n, _, driver)| {
            *n == node
                && matches!(
                    driver,
                    Driver::Timing {
                        to: target,
                        duration_ms: duration,
                        ..
                    } if (*target - to).abs() < 1e-6 && (*duration - duration_ms).abs() < 1e-6
                )
        })
    }

    fn animation_id(&self, node: u32, to: f32) -> Option<u32> {
        self.starts.iter().find_map(|(n, animation, driver)| {
            (*n == node
                && matches!(
                    driver,
                    Driver::Timing { to: target, .. } if (*target - to).abs() < 1e-6
                ))
            .then_some(*animation)
        })
    }

    fn node_with_background(&self, color: Color) -> Option<u32> {
        self.styles
            .iter()
            .find_map(|(id, style)| (style.background_color == color).then_some(*id))
    }

    fn card(&self, palette: Palette) -> Option<u32> {
        self.styles.iter().find_map(|(id, style)| {
            (style.background_color == Color::from(palette.canvas.light)
                && (style.border_radius.0 - CORNER_RADIUS).abs() < 1e-6
                && style.overflow_hidden)
                .then_some(*id)
        })
    }

    fn bound_node(&self, id: u32, prop: nsh_core::animation::AnimationProp) -> Option<u32> {
        self.bindings
            .get(&id)?
            .iter()
            .find_map(|(p, node)| (*p == prop).then_some(*node))
    }

    fn scale_node(&self, card: u32) -> Option<u32> {
        self.bindings.get(&card)?.iter().find_map(|(prop, node)| {
            matches!(prop, nsh_core::animation::AnimationProp::Transform(_)).then_some(*node)
        })
    }

    fn opacity_node(&self, id: u32) -> Option<u32> {
        self.bound_node(id, nsh_core::animation::AnimationProp::Opacity)
    }
}

fn commit(core: &mut Core<ApproxTextEngine>, tree: &mut Tree) {
    if let Some(batch) = core.commit() {
        tree.apply(&batch.items);
    }
}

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

fn settle(core: &mut Core<ApproxTextEngine>, tree: &mut Tree) {
    for _ in 0..8 {
        core.run_component_tasks();
        pump(core);
        commit(core, tree);
    }
}

fn test_core() -> Core<ApproxTextEngine> {
    Core::new(
        ApproxTextEngine,
        Size {
            width: Points(720.),
            height: Points(520.),
        },
    )
}

#[component]
fn Specimen() -> impl IntoElement {
    let open = signal(false);
    let confirmed = signal(0);
    let returned = signal(0);
    let trigger = element_ref();
    view()
        .size_full()
        .child(
            fluent_button("Open", ButtonAppearance::Accent, false, move || {
                open.set(true)
            })
            .element_ref(&trigger),
        )
        .child(fluent_button(
            "Reopen",
            ButtonAppearance::Default,
            false,
            move || open.set(true),
        ))
        .child(text(move || format!("confirmed={}", confirmed.get())))
        .child(text(move || format!("returned={}", returned.get())))
        .child(fluent_dialog_with_focus_return(
            open,
            "Publish draft?",
            "This is a local preview. Nothing will be sent.",
            "Publish",
            trigger,
            move || confirmed.update(|n| *n += 1),
            move || returned.update(|n| *n += 1),
        ))
}

fn open_specimen() -> (Core<ApproxTextEngine>, Tree) {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Specimen>(|| ()));
    settle(&mut core, &mut tree);
    let open = tree.by_label("Open").expect("Open button");
    assert!(core.component_event(open, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    (core, tree)
}

#[component]
fn SettingsSpecimen() -> impl IntoElement {
    let no_default = signal(false);
    let close_only = signal(false);
    let close_default = signal(false);
    let empty = signal(false);
    let confirmed = signal(0);
    let returned = signal(0);
    let trigger = element_ref();
    view()
        .size_full()
        .child(
            fluent_button("Open none", ButtonAppearance::Accent, false, move || {
                no_default.set(true)
            })
            .element_ref(&trigger),
        )
        .child(fluent_button(
            "Open close",
            ButtonAppearance::Default,
            false,
            move || close_only.set(true),
        ))
        .child(fluent_button(
            "Open close default",
            ButtonAppearance::Default,
            false,
            move || close_default.set(true),
        ))
        .child(fluent_button(
            "Open empty",
            ButtonAppearance::Default,
            false,
            move || empty.set(true),
        ))
        .child(text(move || format!("confirmed={}", confirmed.get())))
        .child(text(move || format!("returned={}", returned.get())))
        .child(fluent_dialog_with_settings(
            no_default,
            "No default",
            "Neither button is the default action.",
            DialogSettings::new()
                .primary("Save")
                .close("Cancel")
                .default_button(ContentDialogButton::None),
            trigger,
            move || confirmed.update(|n| *n += 1),
            move || returned.update(|n| *n += 1),
        ))
        .child(fluent_dialog_with_settings(
            close_only,
            "Close only",
            "Only a close button; the hidden primary default falls back to none.",
            DialogSettings::new().close("Dismiss"),
            trigger,
            move || confirmed.update(|n| *n += 1),
            move || returned.update(|n| *n += 1),
        ))
        .child(fluent_dialog_with_settings(
            close_default,
            "Close default",
            "The close button is the default action.",
            DialogSettings::new()
                .primary("Save")
                .close("Close")
                .default_button(ContentDialogButton::Close),
            trigger,
            move || confirmed.update(|n| *n += 1),
            move || returned.update(|n| *n += 1),
        ))
        .child(fluent_dialog_with_settings(
            empty,
            "Empty",
            "No command buttons.",
            DialogSettings::new(),
            trigger,
            move || confirmed.update(|n| *n += 1),
            move || returned.update(|n| *n += 1),
        ))
}

fn open_settings(trigger: &str) -> (Core<ApproxTextEngine>, Tree) {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<SettingsSpecimen>(|| ()));
    settle(&mut core, &mut tree);
    let button = tree.by_label(trigger).expect("settings trigger");
    assert!(core.component_event(button, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    (core, tree)
}

#[test]
fn motion_follows_winui_content_dialog_transition() {
    assert_eq!(OPEN_SCALE_MS, 250.0);
    assert_eq!(CLOSE_SCALE_MS, 167.0);
    assert_eq!(OPACITY_MS, 83.0);
    assert_eq!(SCALE_EASE, Easing::Bezier(0.0, 0.0, 0.0, 1.0));
    assert_eq!(SCALE_POP, 1.05);
    assert_eq!(SCALE_REST, 1.0);

    // Open: 105 % -> 100 % on ControlFastOutSlowIn, fast then settling.
    let open = sample_driver(
        Driver::Timing {
            to: SCALE_REST,
            duration_ms: OPEN_SCALE_MS,
            easing: SCALE_EASE,
            delay_ms: 0.0,
            frame_rate: None,
        },
        SCALE_POP,
        0.01,
        60,
    );
    assert_eq!(open[0], 1.05);
    assert_eq!(*open.last().unwrap(), 1.0);
    assert!(open.windows(2).all(|w| w[1] <= w[0]));
    assert!(open[10] < 1.02, "100 ms is nearly settled: {}", open[10]);

    // Close: 100 % -> 105 % in 167 ms on the same curve.
    let close = sample_driver(
        Driver::Timing {
            to: SCALE_POP,
            duration_ms: CLOSE_SCALE_MS,
            easing: SCALE_EASE,
            delay_ms: 0.0,
            frame_rate: None,
        },
        SCALE_REST,
        0.01,
        60,
    );
    assert_eq!(close[0], 1.0);
    assert_eq!(*close.last().unwrap(), 1.05);
    assert!(
        close.len() <= 20,
        "close lasts 167 ms: {} samples",
        close.len()
    );

    // The card and smoke layer fade linearly over 83 ms in both directions.
    let fade_in = sample_driver(
        Driver::Timing {
            to: 1.0,
            duration_ms: OPACITY_MS,
            easing: Easing::Linear,
            delay_ms: 0.0,
            frame_rate: None,
        },
        0.0,
        0.01,
        20,
    );
    assert_eq!(fade_in[0], 0.0);
    assert_eq!(*fade_in.last().unwrap(), 1.0);
    assert!(
        fade_in.len() <= 12,
        "fade lasts 83 ms: {} samples",
        fade_in.len()
    );
    let fade_out = sample_driver(
        Driver::Timing {
            to: 0.0,
            duration_ms: OPACITY_MS,
            easing: Easing::Linear,
            delay_ms: 0.0,
            frame_rate: None,
        },
        1.0,
        0.01,
        20,
    );
    assert_eq!(fade_out[0], 1.0);
    assert_eq!(*fade_out.last().unwrap(), 0.0);
}

#[test]
fn opening_uses_winui_layout_tokens_and_motion() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Specimen>(|| ()));
    settle(&mut core, &mut tree);
    assert!(tree.modal().is_none(), "hidden dialog is not mounted");

    let open = tree.by_label("Open").expect("Open button");
    assert!(core.component_event(open, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);

    let palette = FluentTheme::system().palette();
    let modal = tree.modal().expect("modal mounted");
    let config = &tree.modals.last().unwrap().1;
    assert_eq!(config.animation, ModalAnimation::None);
    assert!(!config.close_on_escape);
    assert!(!config.close_on_backdrop_press);

    // Content and commands.
    assert!(tree.has_text("Publish draft?"));
    assert!(tree.has_text("This is a local preview. Nothing will be sent."));
    assert!(tree.has_text("Publish"));
    assert!(tree.has_text("Cancel"));
    let primary = tree.by_label("Publish").expect("primary button");
    let cancel = tree.by_label("Cancel").expect("cancel button");
    let row = tree.parents[&primary];
    assert_eq!(tree.parents[&cancel], row);
    let siblings = &tree.children[&row];
    let primary_at = siblings.iter().position(|id| *id == primary).unwrap();
    let cancel_at = siblings.iter().position(|id| *id == cancel).unwrap();
    assert!(
        primary_at < cancel_at,
        "WinUI puts Primary left of Close; tab order follows the tree"
    );
    let primary_frame = &tree.frames[&primary];
    let cancel_frame = &tree.frames[&cancel];
    assert!(
        (primary_frame.size.width.0 - cancel_frame.size.width.0).abs() < 0.5,
        "command buttons stretch to equal widths: {:?} vs {:?}",
        primary_frame.size,
        cancel_frame.size
    );
    assert!(primary_frame.origin.x < cancel_frame.origin.x);
    assert!(
        ((cancel_frame.origin.x.0 - primary_frame.size.width.0 - primary_frame.origin.x.0)
            - BUTTON_SPACING)
            .abs()
            < 0.5
    );
    // Primary is the default button: Accent fill, not disabled; Cancel is Default.
    assert!(!tree.state[&primary].disabled);
    assert!(!tree.state[&cancel].disabled);
    assert!(tree.has_background_in_subtree(primary, Color::from(palette.accent_fill.light)));
    assert!(tree.has_background_in_subtree(cancel, Color::from(palette.control_fill.light)));
    assert!(!tree.has_background_in_subtree(primary, Color::from(palette.control_fill.light)));

    // Card geometry and tokens.
    let card = tree.card(palette).expect("card");
    let card_frame = &tree.frames[&card];
    assert!(card_frame.size.width.0 >= MIN_WIDTH && card_frame.size.width.0 <= MAX_WIDTH);
    assert!(card_frame.size.height.0 >= MIN_HEIGHT && card_frame.size.height.0 <= MAX_HEIGHT);
    let card_style = tree.style(card);
    assert_eq!(card_style.border_radius.0, CORNER_RADIUS);
    assert!(card_style.overflow_hidden);
    assert_eq!(card_style.borders.widths.top.0, BORDER_WIDTH);
    assert_eq!(
        card_style.borders.colors[0],
        Color::from(palette.overlay_edge().light)
    );
    assert!(card_style.effects.is_some(), "elevation shadow");

    // Content area overlay and separator.
    let top = tree
        .styles
        .iter()
        .find_map(|(id, style)| {
            (style.background_color == Color::from(palette.content_dialog_top().light)
                && style.borders.widths.bottom.0 == 1.0
                && style.borders.colors[2] == Color::from(palette.content_dialog_separator().light))
            .then_some(*id)
        })
        .expect("top content overlay with separator");
    let _ = top;

    // Smoke layer: 30 % black, bound to the shared opacity, not a light dismiss.
    let scrim = tree
        .node_with_background(Color::from(palette.scrim()))
        .expect("smoke layer");
    assert_eq!(tree.pointer[&scrim], PointerEvents::Auto);
    assert!(!tree.labels.get(&scrim).and_then(|l| l.as_deref()).is_some());

    // Motion: scale 105 % -> 100 % (250 ms), opacity 0 -> 1 (83 ms, linear).
    let scale = tree.scale_node(card).expect("card scale binding");
    let card_opacity = tree.opacity_node(card).expect("card opacity binding");
    let scrim_opacity = tree.opacity_node(scrim).expect("scrim opacity binding");
    assert_eq!(card_opacity, scrim_opacity, "card and smoke fade together");
    assert_eq!(tree.values[&scale], SCALE_POP);
    assert_eq!(tree.values[&card_opacity], 0.0);
    assert!(tree.timing(scale, SCALE_REST, OPEN_SCALE_MS));
    assert!(tree.timing(card_opacity, 1.0, OPACITY_MS));
    let scale_start = tree
        .starts
        .iter()
        .find_map(|(node, _, driver)| {
            (*node == scale)
                .then_some(driver)
                .and_then(|driver| match driver {
                    Driver::Timing {
                        easing,
                        duration_ms,
                        ..
                    } if (*duration_ms - OPEN_SCALE_MS).abs() < 1e-6 => Some(*easing),
                    _ => None,
                })
        })
        .expect("open scale easing");
    assert_eq!(scale_start, SCALE_EASE);
    let fade_start = tree
        .starts
        .iter()
        .find_map(|(node, _, driver)| {
            (*node == card_opacity)
                .then_some(driver)
                .and_then(|driver| match driver {
                    Driver::Timing {
                        easing,
                        duration_ms,
                        ..
                    } if (*duration_ms - OPACITY_MS).abs() < 1e-6 => Some(*easing),
                    _ => None,
                })
        })
        .expect("open opacity easing");
    assert_eq!(fade_start, Easing::Linear);

    // Initial focus goes to the default (primary) button.
    assert!(
        tree.commands
            .iter()
            .any(|(id, command)| *id == primary && matches!(command, Command::Focus)),
        "primary button takes initial focus: {:?}",
        tree.commands
    );
    assert!(
        !tree
            .commands
            .iter()
            .any(|(id, command)| *id == cancel && matches!(command, Command::Focus)),
        "Cancel is not initially focused"
    );

    // A press on the smoke layer does nothing.
    let pressed = core.component_event(scrim, EventKind::Press, &EventPayload::None);
    settle(&mut core, &mut tree);
    assert!(!pressed || tree.modal() == Some(modal));
    assert!(tree.modal().is_some(), "smoke layer press must not close");
    assert!(tree.has_text("Publish draft?"));
}

#[test]
fn closing_animates_then_unmounts_and_returns_focus() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let (mut core, mut tree) = open_specimen();
    let palette = FluentTheme::system().palette();
    let modal = tree.modal().unwrap();
    let card = tree.card(palette).unwrap();
    let scale = tree.scale_node(card).unwrap();
    let opacity = tree.opacity_node(card).unwrap();
    let primary = tree.by_label("Publish").unwrap();
    let cancel = tree.by_label("Cancel").unwrap();
    let trigger = tree.by_label("Open").unwrap();
    tree.starts.clear();

    // Confirm runs the action, then starts the close transition.
    assert!(core.component_event(primary, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("confirmed=1"));
    assert!(
        tree.modal().is_some(),
        "stays mounted during the exit motion"
    );
    assert!(tree.timing(scale, SCALE_POP, CLOSE_SCALE_MS));
    assert!(tree.timing(opacity, 0.0, OPACITY_MS));
    // Buttons are not disabled (no grey-out) while leaving.
    assert!(!tree.state[&primary].disabled);
    assert!(!tree.state[&cancel].disabled);
    // Hit testing is off while closing.
    let scrim = tree
        .node_with_background(Color::from(palette.scrim()))
        .unwrap();
    assert_eq!(tree.pointer[&card], PointerEvents::None);
    assert_eq!(tree.pointer[&scrim], PointerEvents::None);

    // Focus does not return until the scale animation completes.
    assert!(!tree.has_text("returned=1"));
    let animation = tree.animation_id(scale, SCALE_POP).unwrap();
    let mut finished = vec![Finished::new(animation, true)];
    core.animations_finished(&mut finished);
    settle(&mut core, &mut tree);
    assert!(
        tree.modal().is_none(),
        "dialog unmounts after the exit motion"
    );
    assert!(tree.has_text("returned=1"));
    assert!(
        tree.commands
            .iter()
            .any(|(id, command)| *id == trigger && matches!(command, Command::Focus)),
        "focus returns to the trigger: {:?}",
        tree.commands
    );
    let _ = modal;
}

#[test]
fn cancel_and_escape_close_without_confirming() {
    // Cancel button.
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let (mut core, mut tree) = open_specimen();
    let palette = FluentTheme::system().palette();
    let card = tree.card(palette).unwrap();
    let scale = tree.scale_node(card).unwrap();
    let cancel = tree.by_label("Cancel").unwrap();
    tree.starts.clear();
    assert!(core.component_event(cancel, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("confirmed=0"));
    assert!(tree.timing(scale, SCALE_POP, CLOSE_SCALE_MS));
    let animation = tree.animation_id(scale, SCALE_POP).unwrap();
    core.animations_finished(&mut vec![Finished::new(animation, true)]);
    settle(&mut core, &mut tree);
    assert!(tree.modal().is_none());

    // Escape / back: the modal's native cancel request closes it.
    let (mut core, mut tree) = open_specimen();
    let modal = tree.modal().unwrap();
    let card = tree.card(palette).unwrap();
    let scale = tree.scale_node(card).unwrap();
    tree.starts.clear();
    assert!(core.component_event(modal, EventKind::RequestClose, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("confirmed=0"));
    assert!(tree.timing(scale, SCALE_POP, CLOSE_SCALE_MS));
    let animation = tree.animation_id(scale, SCALE_POP).unwrap();
    core.animations_finished(&mut vec![Finished::new(animation, true)]);
    settle(&mut core, &mut tree);
    assert!(tree.modal().is_none());
}

#[test]
fn reopening_during_exit_reverses_from_live_values() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let (mut core, mut tree) = open_specimen();
    let palette = FluentTheme::system().palette();
    let card = tree.card(palette).unwrap();
    let scale = tree.scale_node(card).unwrap();
    let opacity = tree.opacity_node(card).unwrap();
    let cancel = tree.by_label("Cancel").unwrap();
    let reopen = tree.by_label("Reopen").unwrap();

    tree.starts.clear();
    tree.sets.clear();
    assert!(core.component_event(cancel, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let close_animation = tree.animation_id(scale, SCALE_POP).unwrap();
    assert!(tree.timing(scale, SCALE_POP, CLOSE_SCALE_MS));

    tree.starts.clear();
    tree.sets.clear();
    assert!(core.component_event(reopen, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    // Reverse toward shown from the live scale/opacity, no snap to 1.05/0.
    assert!(tree.timing(scale, SCALE_REST, OPEN_SCALE_MS));
    assert!(tree.timing(opacity, 1.0, OPACITY_MS));
    assert!(
        !tree.sets.iter().any(|(node, value)| {
            (*node == scale && (*value - SCALE_POP).abs() < 1e-6)
                || (*node == opacity && value.abs() < 1e-6)
        }),
        "reopen must not reset to the popped state: {:?}",
        tree.sets
    );
    // The cancelled exit must not unmount the dialog.
    core.animations_finished(&mut vec![Finished::new(close_animation, false)]);
    settle(&mut core, &mut tree);
    assert!(tree.modal().is_some());
    assert!(tree.has_text("Publish draft?"));
}

#[test]
fn reduced_motion_shows_and_hides_instantly() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let mut core = test_core();
    let environment = nsh_core::element::Environment {
        reduce_motion: true,
        ..Default::default()
    };
    core.set_environment(environment);
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Specimen>(|| ()));
    settle(&mut core, &mut tree);

    let open = tree.by_label("Open").unwrap();
    tree.starts.clear();
    tree.sets.clear();
    assert!(core.component_event(open, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let palette = FluentTheme::system().palette();
    let card = tree.card(palette).expect("card shown immediately");
    let scale = tree.scale_node(card).unwrap();
    let opacity = tree.opacity_node(card).unwrap();
    assert!(
        !tree
            .starts
            .iter()
            .any(|(node, _, _)| *node == scale || *node == opacity),
        "no motion when reduced: {:?}",
        tree.starts
    );
    assert_eq!(tree.values[&scale], SCALE_REST);
    assert_eq!(tree.values[&opacity], 1.0);

    let cancel = tree.by_label("Cancel").unwrap();
    let trigger = tree.by_label("Open").unwrap();
    tree.starts.clear();
    assert!(core.component_event(cancel, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.modal().is_none(), "hides without an exit animation");
    assert!(tree.has_text("returned=1"));
    assert!(
        tree.commands
            .iter()
            .any(|(id, command)| *id == trigger && matches!(command, Command::Focus))
    );
}

#[test]
fn turning_reduced_motion_on_finishes_an_exit() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let (mut core, mut tree) = open_specimen();
    let cancel = tree.by_label("Cancel").unwrap();
    tree.starts.clear();
    assert!(core.component_event(cancel, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.modal().is_some());

    let environment = nsh_core::element::Environment {
        reduce_motion: true,
        ..Default::default()
    };
    core.set_environment(environment);
    settle(&mut core, &mut tree);
    assert!(tree.modal().is_none());
    assert!(tree.has_text("returned=1"));
}

#[test]
fn no_default_action_uses_default_buttons_and_first_command_focus() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let (mut core, mut tree) = open_settings("Open none");
    let palette = FluentTheme::system().palette();

    assert!(tree.has_text("No default"));
    assert!(tree.has_text("Neither button is the default action."));
    let primary = tree.by_label("Save").expect("primary button");
    let close = tree.by_label("Cancel").expect("close button");
    assert!(!tree.state[&primary].disabled);
    assert!(!tree.state[&close].disabled);
    assert!(tree.has_background_in_subtree(primary, Color::from(palette.control_fill.light)));
    assert!(tree.has_background_in_subtree(close, Color::from(palette.control_fill.light)));
    assert!(!tree.has_background_in_subtree(primary, Color::from(palette.accent_fill.light)));
    assert!(!tree.has_background_in_subtree(close, Color::from(palette.accent_fill.light)));

    // With no default, initial focus falls to the first command button.
    assert!(
        tree.commands
            .iter()
            .any(|(id, command)| *id == primary && matches!(command, Command::Focus)),
        "primary (first command) takes initial focus: {:?}",
        tree.commands
    );
    assert!(
        !tree
            .commands
            .iter()
            .any(|(id, command)| *id == close && matches!(command, Command::Focus)),
        "close is not initially focused"
    );

    // The primary action still confirms and closes.
    tree.starts.clear();
    assert!(core.component_event(primary, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("confirmed=1"));
    let card = tree.card(palette).expect("card");
    let scale = tree.scale_node(card).unwrap();
    assert!(tree.timing(scale, SCALE_POP, CLOSE_SCALE_MS));
}

#[test]
fn close_only_occupies_right_half_and_closes_without_confirming() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let (mut core, mut tree) = open_settings("Open close");
    let palette = FluentTheme::system().palette();

    assert!(tree.has_text("Close only"));
    assert!(tree.by_label("Save").is_none());
    assert!(tree.by_label("Cancel").is_none());
    let close = tree.by_label("Dismiss").expect("close button");
    assert!(!tree.state[&close].disabled);
    assert!(tree.has_background_in_subtree(close, Color::from(palette.control_fill.light)));
    assert!(!tree.has_background_in_subtree(close, Color::from(palette.accent_fill.light)));

    // A single visible command sits in the right half of the command area.
    let cell = tree.parents[&close];
    let row = tree.parents[&cell];
    let row_frame = &tree.frames[&row];
    let cell_frame = &tree.frames[&cell];
    let close_frame = &tree.frames[&close];
    assert!(
        cell_frame.origin.x.0 + cell_frame.size.width.0 / 2.0
            > row_frame.origin.x.0 + row_frame.size.width.0 / 2.0,
        "lone command should sit on the right: row {:?}, cell {:?}",
        row_frame,
        cell_frame
    );
    assert!(
        (cell_frame.size.width.0 - (row_frame.size.width.0 - 48.0 - BUTTON_SPACING) / 2.0).abs()
            < 1.0,
        "lone command takes one grid column: row {:?}, cell {:?}",
        row_frame,
        cell_frame
    );
    assert!(
        (close_frame.size.width.0 - cell_frame.size.width.0).abs() < 0.5,
        "the lone button fills its column: cell {:?}, button {:?}",
        cell_frame,
        close_frame
    );

    assert!(
        tree.commands
            .iter()
            .any(|(id, command)| *id == close && matches!(command, Command::Focus)),
        "the only command button takes initial focus: {:?}",
        tree.commands
    );

    tree.starts.clear();
    assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("confirmed=0"));
    let card = tree.card(palette).expect("card");
    let scale = tree.scale_node(card).unwrap();
    assert!(tree.timing(scale, SCALE_POP, CLOSE_SCALE_MS));
}

#[test]
fn close_default_marks_close_as_accent_and_focuses_it() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let (_core, tree) = open_settings("Open close default");
    let palette = FluentTheme::system().palette();

    let primary = tree.by_label("Save").expect("primary button");
    let close = tree.by_label("Close").expect("close button");
    assert!(tree.has_background_in_subtree(close, Color::from(palette.accent_fill.light)));
    assert!(tree.has_background_in_subtree(primary, Color::from(palette.control_fill.light)));
    assert!(!tree.has_background_in_subtree(primary, Color::from(palette.accent_fill.light)));
    assert!(
        tree.commands
            .iter()
            .any(|(id, command)| *id == close && matches!(command, Command::Focus)),
        "close default takes initial focus: {:?}",
        tree.commands
    );
    assert!(
        !tree
            .commands
            .iter()
            .any(|(id, command)| *id == primary && matches!(command, Command::Focus)),
        "primary is not initially focused"
    );
}

#[test]
fn no_command_buttons_collapses_the_command_area_and_escape_closes() {
    let runtime = Runtime::default();
    let _entered = runtime.enter();
    let (mut core, mut tree) = open_settings("Open empty");
    let palette = FluentTheme::system().palette();

    assert!(tree.has_text("Empty"));
    assert!(tree.has_text("No command buttons."));
    for label in ["Save", "Cancel", "Dismiss", "Close"] {
        assert!(tree.by_label(label).is_none(), "{label} should be hidden");
    }
    assert!(
        !tree
            .commands
            .iter()
            .any(|(_, command)| matches!(command, Command::Focus)),
        "no command button to focus: {:?}",
        tree.commands
    );

    let modal = tree.modal().expect("modal mounted");
    let card = tree.card(palette).expect("card");
    let scale = tree.scale_node(card).unwrap();
    tree.starts.clear();
    assert!(core.component_event(modal, EventKind::RequestClose, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.timing(scale, SCALE_POP, CLOSE_SCALE_MS));
    let animation = tree.animation_id(scale, SCALE_POP).unwrap();
    core.animations_finished(&mut vec![Finished::new(animation, true)]);
    settle(&mut core, &mut tree);
    assert!(tree.modal().is_none());
    assert!(tree.has_text("returned=1"));
}
