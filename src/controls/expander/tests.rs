use super::*;
use nsh_core::{
    AccessibilityRole, AccessibilityState, ApproxTextEngine, Color, Core, EventKind, EventPayload,
    KeyEvent, MountItem, PayloadValue, Points, Size,
    animation::{AnimationOp, Finished, sample_easing},
    element::{JsEvent, Root},
    geometry::point,
    keymap::Modifiers,
};
use std::collections::HashMap;

type CornerRadii = (Option<f32>, Option<f32>, Option<f32>, Option<f32>);

#[derive(Clone, Default)]
struct Entry {
    label: Option<String>,
    state: AccessibilityState,
    role: Option<AccessibilityRole>,
    a11y_hidden: bool,
    actions: Vec<String>,
    text: Option<String>,
    background: Option<Color>,
    border_widths: Option<(f32, f32, f32, f32)>,
    border_color: Option<Color>,
    corners: Option<CornerRadii>,
    style_hidden: Option<bool>,
    size: Option<(f32, f32)>,
    origin: Option<(f32, f32)>,
}

#[derive(Default)]
struct Tree {
    entries: HashMap<u32, Entry>,
    created_values: Vec<(u32, f32)>,
    anim_values: HashMap<u32, f32>,
    anim_sets: Vec<(u32, f32)>,
    anim_starts: Vec<(u32, Vec<u32>)>,
}

impl Tree {
    fn apply(&mut self, items: &[MountItem]) {
        for item in items {
            match item {
                MountItem::ViewProps { id, props } => {
                    let entry = self.entries.entry(*id).or_default();
                    entry.label = props.accessibility.label.as_deref().map(str::to_owned);
                    entry.state = props.accessibility.state;
                    entry.role = Some(props.accessibility.role);
                    entry.a11y_hidden = props.accessibility.hidden;
                    entry.actions = props
                        .accessibility
                        .actions
                        .iter()
                        .map(|action| action.name.to_string())
                        .collect();
                }
                MountItem::AccessibilityLabel { id, label } => {
                    self.entries.entry(*id).or_default().label =
                        label.as_deref().map(str::to_owned);
                }
                MountItem::Text { id, text, .. } => {
                    self.entries.entry(*id).or_default().text = Some(text.text.clone());
                }
                MountItem::ViewStyle { id, style } => {
                    let entry = self.entries.entry(*id).or_default();
                    entry.background = Some(style.background_color);
                    entry.border_widths = Some((
                        style.borders.widths.top.0,
                        style.borders.widths.right.0,
                        style.borders.widths.bottom.0,
                        style.borders.widths.left.0,
                    ));
                    entry.border_color = Some(style.borders.colors[0]);
                    entry.corners = Some((
                        style.corner_radius.top_left.map(|p| p.0),
                        style.corner_radius.top_right.map(|p| p.0),
                        style.corner_radius.bottom_right.map(|p| p.0),
                        style.corner_radius.bottom_left.map(|p| p.0),
                    ));
                    entry.style_hidden = Some(style.hidden);
                }
                MountItem::Frame { id, frame } => {
                    let entry = self.entries.entry(*id).or_default();
                    entry.size = Some((frame.size.width.0, frame.size.height.0));
                    entry.origin = Some((frame.origin.x.0, frame.origin.y.0));
                }
                MountItem::Animation(AnimationOp::CreateValue { node, value }) => {
                    self.created_values.push((*node, *value));
                    self.anim_values.insert(*node, *value);
                }
                MountItem::Animation(AnimationOp::Set { node, value }) => {
                    self.anim_sets.push((*node, *value));
                    self.anim_values.insert(*node, *value);
                }
                MountItem::Animation(AnimationOp::StartComposite {
                    animation, spec, ..
                }) => {
                    let mut nodes = Vec::new();
                    spec.nodes(&mut nodes);
                    self.anim_starts.push((*animation, nodes));
                }
                MountItem::Delete { id } => {
                    self.entries.remove(id);
                }
                _ => {}
            }
        }
    }

    fn by_label(&self, label: &str) -> Option<u32> {
        self.entries
            .iter()
            .find_map(|(id, entry)| (entry.label.as_deref() == Some(label)).then_some(*id))
    }

    fn has_text(&self, expected: &str) -> bool {
        self.entries
            .values()
            .any(|entry| entry.text.as_deref() == Some(expected))
    }

    fn entry(&self, id: u32) -> &Entry {
        &self.entries[&id]
    }

    fn header_of(&self, root: u32) -> u32 {
        let (width, _) = self.entry(root).size.expect("root frame");
        self.entries
            .iter()
            .find_map(|(id, entry)| {
                let (w, h) = entry.size?;
                let top = entry.border_widths?.0;
                (*id != root && top >= 1.0 && (w - width).abs() < 0.5 && (h - 48.0).abs() < 0.5)
                    .then_some(*id)
            })
            .expect("header view")
    }

    fn content_card(&self, up: bool) -> u32 {
        self.entries
            .iter()
            .find_map(|(id, entry)| {
                let (tl, tr, br, bl) = entry.corners?;
                let (top, right, bottom, left) = entry.border_widths?;
                let matches = if up {
                    tl.is_some()
                        && tr.is_some()
                        && br.is_none()
                        && bl.is_none()
                        && (top - 1.0).abs() < 0.01
                        && (bottom).abs() < 0.01
                } else {
                    tl.is_none()
                        && tr.is_none()
                        && br.is_some()
                        && bl.is_some()
                        && top.abs() < 0.01
                        && (bottom - 1.0).abs() < 0.01
                };
                (matches && (right - 1.0).abs() < 0.01 && (left - 1.0).abs() < 0.01).then_some(*id)
            })
            .expect("content card view")
    }

    fn chevron_box(&self) -> u32 {
        self.entries
            .iter()
            .find_map(|(id, entry)| {
                let (w, h) = entry.size?;
                ((w - 32.0).abs() < 0.01 && (h - 32.0).abs() < 0.01).then_some(*id)
            })
            .expect("chevron box")
    }

    fn style_hidden_count(&self) -> usize {
        self.entries
            .values()
            .filter(|entry| entry.style_hidden == Some(true))
            .count()
    }

    fn content_node(&self) -> u32 {
        assert!(
            self.created_values.len() >= 4,
            "expected content + three chevron animated values: {:?}",
            self.created_values
        );
        self.created_values[0].0
    }

    fn animation_for(&self, node: u32) -> Option<u32> {
        self.anim_starts
            .iter()
            .rev()
            .find_map(|(animation, nodes)| nodes.contains(&node).then_some(*animation))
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
    for _ in 0..4 {
        pump(core);
        core.run_component_tasks();
        commit(core, tree);
    }
}

fn test_core() -> Core<ApproxTextEngine> {
    Core::new(
        ApproxTextEngine,
        Size {
            width: Points(420.0),
            height: Points(600.0),
        },
    )
}

fn mouse_event() -> EventPayload {
    EventPayload::Mouse(MouseEvent::new(
        point(px(10.0), px(10.0)),
        point(px(10.0), px(10.0)),
        Modifiers::default(),
        None,
    ))
}

fn key_event(key: &'static str) -> KeyEvent {
    let mut event = KeyEvent::default();
    event.key = key.into();
    event.default_prevented = true;
    event
}

fn action_payload(name: &str) -> EventPayload {
    EventPayload::Map(vec![("actionName", PayloadValue::Str(name.to_owned()))])
}

fn finish(core: &mut Core<ApproxTextEngine>, animation: u32, finished: bool) {
    let mut list = vec![Finished::new(animation, finished)];
    core.animations_finished(&mut list);
}

fn near(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 1e-3
}

fn assert_chevron(tree: &Tree, rotation: f32, x: f32, y: f32) {
    let created = &tree.created_values;
    assert!(
        created.len() >= 4,
        "expected content + three chevron animated values: {created:?}"
    );
    let r = tree.anim_values[&created[1].0];
    let tx = tree.anim_values[&created[2].0];
    let ty = tree.anim_values[&created[3].0];
    assert!(
        near(r, rotation) && near(tx, x) && near(ty, y),
        "chevron ({r}, {tx}, {ty}) != ({rotation}, {x}, {y}); created {created:?}"
    );
}

fn body() -> impl IntoElement {
    view()
        .flex_col()
        .child(text("Body copy"))
        .child(text("Second line"))
}

#[component]
fn Controlled() -> impl IntoElement {
    provide_context(FluentTheme::system());
    let expanded = signal(false);
    let changes = signal(0_u32);
    view()
        .flex_col()
        .child(fluent_expander(
            "System",
            expanded,
            ExpanderSettings::new(),
            move |next| {
                changes.update(|count| *count += 1);
                expanded.set(next);
            },
            body(),
        ))
        .child(text(move || format!("changes {}", changes.get())))
}

#[component]
fn Nested() -> impl IntoElement {
    provide_context(FluentTheme::system().with_reduced_motion());
    let outer = signal(true);
    let outer_changes = signal(0_u32);
    let inner = signal(false);
    let inner_changes = signal(0_u32);
    view()
        .flex_col()
        .child(fluent_expander(
            "Outer",
            outer,
            ExpanderSettings::new(),
            move |next| {
                outer_changes.update(|count| *count += 1);
                outer.set(next);
            },
            view().flex_col().child(fluent_expander(
                "Inner",
                inner,
                ExpanderSettings::new(),
                move |next| {
                    inner_changes.update(|count| *count += 1);
                    inner.set(next);
                },
                text("Inner body"),
            )),
        ))
        .child(text(move || {
            format!("outer changes {}", outer_changes.get())
        }))
        .child(text(move || {
            format!("inner changes {}", inner_changes.get())
        }))
}

#[component]
fn ReducedDown() -> impl IntoElement {
    provide_context(FluentTheme::system().with_reduced_motion());
    let expanded = signal(false);
    let changes = signal(0_u32);
    view()
        .flex_col()
        .child(fluent_expander(
            "System",
            expanded,
            ExpanderSettings::new(),
            move |next| {
                changes.update(|count| *count += 1);
                expanded.set(next);
            },
            body(),
        ))
        .child(text(move || format!("changes {}", changes.get())))
}

#[component]
fn ReducedUp() -> impl IntoElement {
    provide_context(FluentTheme::system().with_reduced_motion());
    let expanded = signal(false);
    let changes = signal(0_u32);
    view()
        .flex_col()
        .child(fluent_expander(
            "Section up",
            expanded,
            ExpanderSettings::new().up(),
            move |next| {
                changes.update(|count| *count += 1);
                expanded.set(next);
            },
            body(),
        ))
        .child(text(move || format!("changes {}", changes.get())))
}

#[component]
fn InitialOpen() -> impl IntoElement {
    provide_context(FluentTheme::system().with_reduced_motion());
    let expanded = signal(true);
    fluent_expander(
        "Open by default",
        expanded,
        ExpanderSettings::new(),
        move |next| expanded.set(next),
        body(),
    )
}

#[component]
fn Disabled() -> impl IntoElement {
    provide_context(FluentTheme::system().with_reduced_motion());
    let expanded = signal(false);
    let changes = signal(0_u32);
    view()
        .flex_col()
        .child(fluent_expander(
            "Locked",
            expanded,
            ExpanderSettings::new().disabled(true),
            move |next| {
                changes.update(|count| *count += 1);
                expanded.set(next);
            },
            body(),
        ))
        .child(text(move || format!("changes {}", changes.get())))
}

#[component]
fn CustomHeader() -> impl IntoElement {
    provide_context(FluentTheme::system().with_reduced_motion());
    let expanded = signal(false);
    let changes = signal(0_u32);
    let header = view()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(text("Advanced"))
        .child(text("secondary").text_color(AdaptiveColor::TRANSPARENT));
    fluent_expander_with_header(
        "Advanced options",
        header,
        expanded,
        ExpanderSettings::new(),
        move |next| {
            changes.update(|count| *count += 1);
            expanded.set(next);
        },
        body(),
    )
}

#[test]
fn header_look_matches_winui_theme_resources() {
    let light = Palette::STANDARD;
    let normal = header_look(light, Interaction::Normal);
    assert_eq!(normal.foreground, light.ink);
    assert_eq!(normal.border, light.section_border);
    assert_eq!(normal.chevron_background, AdaptiveColor::TRANSPARENT);
    assert_eq!(normal.chevron_border, AdaptiveColor::TRANSPARENT);

    let hover = header_look(light, Interaction::Hover);
    assert_eq!(hover.foreground, light.ink);
    assert_eq!(hover.border, light.section_border);
    assert_eq!(hover.chevron_background, light.subtle_fill_hover);
    assert_eq!(hover.chevron_border, AdaptiveColor::TRANSPARENT);

    let pressed = header_look(light, Interaction::Pressed);
    assert_eq!(pressed.chevron_background, light.subtle_fill_pressed);
    assert_eq!(pressed.foreground, light.ink);

    let disabled = header_look(light, Interaction::Disabled);
    assert_eq!(disabled.foreground, light.disabled_text);
    assert_eq!(disabled.border, light.section_border);
    assert_eq!(disabled.chevron_background, AdaptiveColor::TRANSPARENT);
    assert_eq!(disabled.chevron_border, AdaptiveColor::TRANSPARENT);

    assert_eq!(header_background(light), HEADER_FILL);
    assert_eq!(HEADER_FILL.light.a, 179.0 / 255.0);
    assert_eq!(HEADER_FILL.dark.a, 13.0 / 255.0);
    assert_eq!(content_background(light), CONTENT_FILL);
    assert_eq!(CONTENT_FILL.light.l, 246.0 / 255.0);
    assert_eq!(CONTENT_FILL.light.a, 128.0 / 255.0);
    assert_eq!(CONTENT_FILL.dark.a, 8.0 / 255.0);
    assert_eq!(content_border(light), light.section_border);

    let hc = FluentTheme::system().with_high_contrast_preview().palette();
    assert!(hc.high_contrast);
    assert_eq!(header_background(hc), hc.control_fill);
    assert_eq!(content_background(hc), hc.surface);
    assert_eq!(content_border(hc), hc.ink);
    let hc_normal = header_look(hc, Interaction::Normal);
    assert_eq!(hc_normal.foreground, hc.ink);
    assert_eq!(hc_normal.border, hc.ink);
    assert_eq!(hc_normal.chevron_background, hc.control_fill);
    assert_eq!(hc_normal.chevron_border, hc.ink);
    for interaction in [Interaction::Hover, Interaction::Pressed] {
        let look = header_look(hc, interaction);
        assert_eq!(look.foreground, hc.action);
        assert_eq!(look.border, hc.action);
        assert_eq!(look.chevron_background, AdaptiveColor::TRANSPARENT);
        assert_eq!(look.chevron_border, hc.action);
    }
    let hc_disabled = header_look(hc, Interaction::Disabled);
    assert_eq!(hc_disabled.foreground, hc.disabled_text);
    assert_eq!(hc_disabled.border, hc.disabled_text);
    assert_eq!(hc_disabled.chevron_background, hc.control_fill);
    assert_eq!(hc_disabled.chevron_border, hc.disabled_text);
}

#[test]
fn slide_plan_matches_winui_storyboards() {
    // ExpandDown: from -height to 0 over 333 ms on (0, 0, 0, 1).
    let down = slide_plan(true, false, 120.0);
    assert_eq!(down.duration_ms, 333.0);
    assert_eq!(down.keyframes.len(), 2);
    assert_eq!(down.keyframes[0].offset, Some(0.0));
    assert_eq!(down.keyframes[0].value, -120.0);
    assert_eq!(
        down.keyframes[0].easing,
        Some(Easing::Bezier(0.0, 0.0, 0.0, 1.0))
    );
    assert_eq!(down.keyframes[1].offset, Some(1.0));
    assert_eq!(down.keyframes[1].value, 0.0);
    assert_eq!(down.keyframes[1].easing, None);

    // ExpandUp: from +height to 0 with the same timing and curve.
    let up = slide_plan(true, true, 120.0);
    assert_eq!(up.duration_ms, 333.0);
    assert_eq!(up.keyframes[0].value, 120.0);
    assert_eq!(up.keyframes[0].easing, down.keyframes[0].easing);
    assert_eq!(up.keyframes[1].value, 0.0);

    // CollapseUp: 0 to -height over 167 ms on (1, 1, 0, 1), hidden at 167 ms.
    let collapse_down = slide_plan(false, false, 120.0);
    assert_eq!(collapse_down.duration_ms, 167.0);
    assert_eq!(collapse_down.keyframes.len(), 2);
    assert_eq!(collapse_down.keyframes[0].offset, Some(0.0));
    assert_eq!(collapse_down.keyframes[0].value, 0.0);
    assert_eq!(
        collapse_down.keyframes[0].easing,
        Some(Easing::Bezier(1.0, 1.0, 0.0, 1.0))
    );
    assert_eq!(collapse_down.keyframes[1].offset, Some(1.0));
    assert_eq!(collapse_down.keyframes[1].value, -120.0);

    // CollapseDown: 0 to +height finishing at 167 ms, then holding until the
    // Visibility key at 200 ms.
    let collapse_up = slide_plan(false, true, 120.0);
    assert_eq!(collapse_up.duration_ms, 200.0);
    assert_eq!(collapse_up.keyframes.len(), 3);
    assert_eq!(collapse_up.keyframes[0].offset, Some(0.0));
    assert_eq!(collapse_up.keyframes[0].value, 0.0);
    assert_eq!(
        collapse_up.keyframes[0].easing,
        Some(Easing::Bezier(1.0, 1.0, 0.0, 1.0))
    );
    assert_eq!(collapse_up.keyframes[1].offset, Some(167.0 / 200.0));
    assert_eq!(collapse_up.keyframes[1].value, 120.0);
    assert_eq!(collapse_up.keyframes[1].easing, None);
    assert_eq!(collapse_up.keyframes[2].offset, Some(1.0));
    assert_eq!(collapse_up.keyframes[2].value, 120.0);

    // Both curves are monotone and eased as in the WinUI splines.
    let expand = sample_easing(Easing::Bezier(0.0, 0.0, 0.0, 1.0), 20);
    assert_eq!(expand[0], 0.0);
    assert_eq!(*expand.last().unwrap(), 1.0);
    assert!(expand.windows(2).all(|w| w[1] >= w[0]));
    // Ease-out: the curve reaches half its distance before the midpoint.
    assert!(expand[5] > 0.5, "expand at 25%: {}", expand[5]);
    let collapse = sample_easing(Easing::Bezier(1.0, 1.0, 0.0, 1.0), 20);
    assert_eq!(collapse[0], 0.0);
    assert_eq!(*collapse.last().unwrap(), 1.0);
    assert!(collapse.windows(2).all(|w| w[1] >= w[0]));
    // The template's spline also reaches a large part of its distance early.
    assert!(collapse[5] > 0.25, "collapse at 25%: {}", collapse[5]);
    assert!(collapse[10] > 0.8, "collapse at 50%: {}", collapse[10]);
}

#[test]
fn initial_state_is_collapsed_and_accessible() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Controlled>(|| ()));
    settle(&mut core, &mut tree);

    let root = tree.by_label("System").expect("expander root");
    let entry = tree.entry(root);
    assert_eq!(entry.role, Some(AccessibilityRole::Button));
    assert_eq!(entry.state.expanded, Some(false));
    assert!(!entry.state.disabled);
    assert_eq!(entry.actions, ["activate", "expand", "collapse"]);
    assert!(tree.has_text("System"));
    assert!(tree.has_text("Body copy"));
    assert!(tree.has_text("changes 0"));

    let (w, h) = entry.size.expect("root frame");
    assert!(w >= 96.0, "root min width: {w}");
    assert!(near(h, 48.0), "collapsed root height: {h}");
    assert_eq!(tree.style_hidden_count(), 1, "content wrapper hidden");

    let header = tree.header_of(root);
    let header_entry = tree.entry(header);
    assert_eq!(
        header_entry.corners,
        Some((Some(4.0), Some(4.0), Some(4.0), Some(4.0)))
    );
    assert_eq!(
        header_entry.background,
        Some(Color::from(HEADER_FILL.light))
    );
    assert_eq!(header_entry.border_widths, Some((1.0, 1.0, 1.0, 1.0)));
    assert!(header_entry.a11y_hidden);

    let card = tree.content_card(false);
    let card_entry = tree.entry(card);
    assert_eq!(card_entry.background, Some(Color::from(CONTENT_FILL.light)));
    assert_eq!(card_entry.border_widths, Some((0.0, 1.0, 1.0, 1.0)));
    assert_eq!(
        card_entry.border_color,
        Some(Color::from(Palette::STANDARD.section_border.light))
    );
    let chevron = tree.chevron_box();
    assert_eq!(
        tree.entry(chevron).background,
        Some(Color::from(AdaptiveColor::TRANSPARENT.light))
    );
    assert_eq!(
        tree.entry(chevron).border_widths,
        Some((0.0, 0.0, 0.0, 0.0))
    );
    assert_chevron(&tree, 0.0, 0.042_749_9, -0.019_249_9);
}

#[test]
fn reduced_motion_expand_and_collapse_show_and_hide_content() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ReducedDown>(|| ()));
    settle(&mut core, &mut tree);

    let root = tree.by_label("System").expect("root");
    assert!(near(tree.entry(root).size.unwrap().1, 48.0));
    let header = tree.header_of(root);
    let card = tree.content_card(false);
    let card_height = tree.entry(card).size.expect("card frame").1;
    assert!(card_height > 48.0, "two line content: {card_height}");

    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("activate")
    ));
    settle(&mut core, &mut tree);

    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(true));
    assert!(tree.has_text("changes 1"));
    assert_eq!(tree.style_hidden_count(), 0);
    let (_, root_height) = tree.entry(root).size.unwrap();
    assert!(
        near(root_height, 48.0 + card_height),
        "expanded height {root_height} vs {}",
        48.0 + card_height
    );
    assert_eq!(
        tree.entry(header).corners,
        Some((Some(4.0), Some(4.0), Some(0.0), Some(0.0)))
    );
    assert_eq!(
        tree.entry(card).corners,
        Some((None, None, Some(4.0), Some(4.0)))
    );
    assert_chevron(&tree, 180.0, 0.0, 0.0);

    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("collapse")
    ));
    settle(&mut core, &mut tree);

    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(false));
    assert!(tree.has_text("changes 2"));
    assert_eq!(tree.style_hidden_count(), 1);
    assert!(near(tree.entry(root).size.unwrap().1, 48.0));
    assert_eq!(
        tree.entry(header).corners,
        Some((Some(4.0), Some(4.0), Some(4.0), Some(4.0)))
    );
    assert_chevron(&tree, 0.0, 0.042_749_9, -0.019_249_9);
}

#[test]
fn hover_and_press_drive_chevron_poses_and_header_styles() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ReducedDown>(|| ()));
    settle(&mut core, &mut tree);

    let root = tree.by_label("System").expect("root");
    let header = tree.header_of(root);
    let chevron = tree.chevron_box();
    assert_eq!(
        tree.entry(chevron).background,
        Some(Color::from(AdaptiveColor::TRANSPARENT.light))
    );
    assert_eq!(
        tree.entry(header).border_color,
        Some(Color::from(Palette::STANDARD.section_border.light))
    );

    assert!(core.component_event(header, EventKind::MouseEnter, &mouse_event()));
    settle(&mut core, &mut tree);
    assert_eq!(
        tree.entry(chevron).background,
        Some(Color::from(Palette::STANDARD.subtle_fill_hover.light))
    );
    assert_chevron(&tree, 0.0, 0.0, 0.0);

    assert!(core.component_event(header, EventKind::PressDown, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert_eq!(
        tree.entry(chevron).background,
        Some(Color::from(Palette::STANDARD.subtle_fill_pressed.light))
    );
    assert_chevron(&tree, 0.0, 0.0, -0.5);

    assert!(core.component_event(header, EventKind::MouseLeave, &mouse_event()));
    settle(&mut core, &mut tree);
    assert_eq!(
        tree.entry(chevron).background,
        Some(Color::from(AdaptiveColor::TRANSPARENT.light))
    );
    assert_chevron(&tree, 0.0, 0.042_749_9, -0.019_249_9);

    assert!(core.component_event(header, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(true));
    assert_chevron(&tree, 180.0, 0.0, 0.0);

    let header = tree.header_of(root);
    assert!(core.component_event(header, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(false));
    assert_chevron(&tree, 0.0, 0.042_749_9, -0.019_249_9);
}

#[test]
fn keyboard_activation_requires_own_focus() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ReducedDown>(|| ()));
    settle(&mut core, &mut tree);

    let root = tree.by_label("System").expect("root");
    let enter = key_event("Enter");
    assert!(core.component_event(root, EventKind::KeyDown, &EventPayload::Key(enter.clone())));
    settle(&mut core, &mut tree);
    assert!(core.component_event(root, EventKind::KeyUp, &EventPayload::Key(enter)));
    settle(&mut core, &mut tree);
    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(false));
    assert!(tree.has_text("changes 0"));

    assert!(core.component_event(root, EventKind::Focus, &EventPayload::None));
    settle(&mut core, &mut tree);
    let space = key_event(" ");
    assert!(core.component_event(root, EventKind::KeyDown, &EventPayload::Key(space.clone())));
    settle(&mut core, &mut tree);
    assert!(core.component_event(root, EventKind::Blur, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(core.component_event(root, EventKind::KeyUp, &EventPayload::Key(space)));
    settle(&mut core, &mut tree);
    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(false));
    assert!(tree.has_text("changes 0"));
}

#[test]
fn nested_child_keyboard_does_not_activate_outer_expander() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Nested>(|| ()));
    settle(&mut core, &mut tree);

    let outer = tree.by_label("Outer").expect("outer");
    let inner = tree.by_label("Inner").expect("inner");
    assert_eq!(tree.entry(outer).state.expanded, Some(true));
    assert_eq!(tree.entry(inner).state.expanded, Some(false));

    assert!(core.component_event(outer, EventKind::Focus, &EventPayload::None));
    assert!(core.component_event(outer, EventKind::Blur, &EventPayload::None));
    assert!(core.component_event(inner, EventKind::Focus, &EventPayload::None));
    settle(&mut core, &mut tree);

    // The platform sends a focused view's keys to it and every ancestor.
    for key in [key_event(" "), key_event("Enter")] {
        assert!(core.component_event(inner, EventKind::KeyDown, &EventPayload::Key(key.clone())));
        assert!(core.component_event(outer, EventKind::KeyDown, &EventPayload::Key(key.clone())));
        settle(&mut core, &mut tree);
        assert!(core.component_event(inner, EventKind::KeyUp, &EventPayload::Key(key.clone())));
        assert!(core.component_event(outer, EventKind::KeyUp, &EventPayload::Key(key)));
        settle(&mut core, &mut tree);
    }

    let outer = tree.by_label("Outer").expect("outer");
    let inner = tree.by_label("Inner").expect("inner");
    assert_eq!(tree.entry(outer).state.expanded, Some(true));
    assert_eq!(tree.entry(inner).state.expanded, Some(false));
    assert!(tree.has_text("outer changes 0"));
    assert!(tree.has_text("inner changes 2"));
}

#[test]
fn keyboard_activates_on_key_up_and_cancels_on_blur() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ReducedDown>(|| ()));
    settle(&mut core, &mut tree);

    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(root, EventKind::Focus, &EventPayload::None));
    settle(&mut core, &mut tree);
    let enter = key_event("Enter");
    assert!(core.component_event(root, EventKind::KeyDown, &EventPayload::Key(enter.clone())));
    settle(&mut core, &mut tree);
    assert_eq!(
        tree.entry(tree.by_label("System").unwrap()).state.expanded,
        Some(false)
    );
    // Holding the key shows the pressed chevron state.
    assert_chevron(&tree, 0.0, 0.0, -0.5);

    assert!(core.component_event(root, EventKind::KeyUp, &EventPayload::Key(enter)));
    settle(&mut core, &mut tree);
    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(true));
    assert!(tree.has_text("changes 1"));

    // Space arms, blur cancels, so the key up does nothing.
    let space = key_event(" ");
    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(root, EventKind::KeyDown, &EventPayload::Key(space.clone())));
    settle(&mut core, &mut tree);
    assert!(core.component_event(root, EventKind::Blur, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(core.component_event(root, EventKind::KeyUp, &EventPayload::Key(space)));
    settle(&mut core, &mut tree);
    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(true));
    assert!(tree.has_text("changes 1"));

    // A repeated key down does not arm a new press.
    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(root, EventKind::Focus, &EventPayload::None));
    settle(&mut core, &mut tree);
    let mut repeat = key_event("Enter");
    repeat.repeat = true;
    assert!(core.component_event(root, EventKind::KeyDown, &EventPayload::Key(repeat)));
    settle(&mut core, &mut tree);
    assert!(core.component_event(
        root,
        EventKind::KeyUp,
        &EventPayload::Key(key_event("Enter"))
    ));
    settle(&mut core, &mut tree);
    assert_eq!(
        tree.entry(tree.by_label("System").unwrap()).state.expanded,
        Some(true)
    );
}

#[test]
fn accessibility_actions_expand_and_collapse() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ReducedDown>(|| ()));
    settle(&mut core, &mut tree);

    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("expand")
    ));
    settle(&mut core, &mut tree);
    assert_eq!(
        tree.entry(tree.by_label("System").unwrap()).state.expanded,
        Some(true)
    );

    // expand again is a no-op and does not call back.
    let root = tree.by_label("System").expect("root");
    core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("expand"),
    );
    settle(&mut core, &mut tree);
    assert!(tree.has_text("changes 1"));

    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("collapse")
    ));
    settle(&mut core, &mut tree);
    assert_eq!(
        tree.entry(tree.by_label("System").unwrap()).state.expanded,
        Some(false)
    );
    assert!(tree.has_text("changes 2"));

    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("activate")
    ));
    settle(&mut core, &mut tree);
    assert_eq!(
        tree.entry(tree.by_label("System").unwrap()).state.expanded,
        Some(true)
    );
    assert!(tree.has_text("changes 3"));
}

#[test]
fn disabled_expander_ignores_pointer_keys_and_actions() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Disabled>(|| ()));
    settle(&mut core, &mut tree);

    let root = tree.by_label("Locked").expect("root");
    let entry = tree.entry(root);
    assert!(entry.state.disabled);
    assert_eq!(entry.state.expanded, Some(false));
    assert!(entry.actions.is_empty());
    assert!(near(entry.size.unwrap().1, 48.0));

    let header = tree.header_of(root);
    core.component_event(header, EventKind::MouseEnter, &mouse_event());
    core.component_event(header, EventKind::Press, &EventPayload::None);
    settle(&mut core, &mut tree);
    let root = tree.by_label("Locked").expect("root");
    core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("expand"),
    );
    core.component_event(
        root,
        EventKind::KeyDown,
        &EventPayload::Key(key_event("Enter")),
    );
    core.component_event(
        root,
        EventKind::KeyUp,
        &EventPayload::Key(key_event("Enter")),
    );
    settle(&mut core, &mut tree);

    let root = tree.by_label("Locked").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(false));
    assert!(tree.has_text("changes 0"));
    assert_eq!(tree.style_hidden_count(), 1);
    let chevron = tree.chevron_box();
    assert_eq!(
        tree.entry(chevron).background,
        Some(Color::from(AdaptiveColor::TRANSPARENT.light))
    );
}

#[test]
fn up_direction_places_content_above_and_flips_corners_and_chevron() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ReducedUp>(|| ()));
    settle(&mut core, &mut tree);

    let root = tree.by_label("Section up").expect("root");
    let header = tree.header_of(root);
    let card = tree.content_card(true);
    assert_eq!(
        tree.entry(header).corners,
        Some((Some(4.0), Some(4.0), Some(4.0), Some(4.0)))
    );
    assert_eq!(tree.entry(card).border_widths, Some((1.0, 1.0, 0.0, 1.0)));
    assert_eq!(
        tree.entry(card).corners,
        Some((Some(4.0), Some(4.0), None, None))
    );
    assert!(near(tree.entry(header).origin.unwrap().1, 0.0));
    // Collapsed with ExpandDirection=Up starts in the NormalOn pose.
    assert_chevron(&tree, 180.0, 0.0, 0.0);

    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("activate")
    ));
    settle(&mut core, &mut tree);

    let root = tree.by_label("Section up").expect("root");
    let header = tree.header_of(root);
    let card = tree.content_card(true);
    assert_eq!(tree.entry(root).state.expanded, Some(true));
    assert_eq!(tree.style_hidden_count(), 0);
    assert_eq!(
        tree.entry(header).corners,
        Some((Some(0.0), Some(0.0), Some(4.0), Some(4.0)))
    );
    assert_eq!(
        tree.entry(card).corners,
        Some((Some(4.0), Some(4.0), None, None))
    );
    let card_height = tree.entry(card).size.unwrap().1;
    let header_y = tree.entry(header).origin.unwrap().1;
    assert!(
        near(header_y, card_height),
        "Up header sits below content: {header_y} vs {card_height}"
    );
    let root_height = tree.entry(root).size.unwrap().1;
    assert!(near(root_height, 48.0 + card_height));
    // Expanded with ExpandDirection=Up ends in the NormalOff pose.
    assert_chevron(&tree, 0.0, 0.042_749_9, -0.019_249_9);
}

#[test]
fn initially_expanded_shows_content_at_once() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<InitialOpen>(|| ()));
    settle(&mut core, &mut tree);

    let root = tree.by_label("Open by default").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(true));
    assert_eq!(tree.style_hidden_count(), 0);
    let header = tree.header_of(root);
    assert_eq!(
        tree.entry(header).corners,
        Some((Some(4.0), Some(4.0), Some(0.0), Some(0.0)))
    );
    let root_height = tree.entry(root).size.unwrap().1;
    assert!(root_height > 48.0);
    assert_chevron(&tree, 180.0, 0.0, 0.0);

    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("collapse")
    ));
    settle(&mut core, &mut tree);
    let root = tree.by_label("Open by default").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(false));
    assert_eq!(tree.style_hidden_count(), 1);
    assert!(near(tree.entry(root).size.unwrap().1, 48.0));
}

#[test]
fn custom_header_uses_explicit_accessible_name() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<CustomHeader>(|| ()));
    settle(&mut core, &mut tree);

    let root = tree.by_label("Advanced options").expect("root");
    assert!(tree.by_label("Advanced").is_none());
    assert!(tree.has_text("Advanced"));
    assert!(tree.has_text("secondary"));
    assert_eq!(tree.entry(root).role, Some(AccessibilityRole::Button));
    assert_eq!(tree.entry(root).state.expanded, Some(false));
    assert_eq!(tree.style_hidden_count(), 1);

    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("activate")
    ));
    settle(&mut core, &mut tree);
    let root = tree.by_label("Advanced options").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(true));
    assert_eq!(tree.style_hidden_count(), 0);
}

#[test]
fn slide_animation_seeds_its_start_pose_before_playing() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Controlled>(|| ()));
    settle(&mut core, &mut tree);

    let content = tree.content_node();
    let card = tree.content_card(false);
    let height = tree.entry(card).size.expect("card frame").1;
    let root = tree.by_label("System").expect("root");
    tree.anim_sets.clear();
    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("activate")
    ));
    settle(&mut core, &mut tree);
    let index = tree
        .anim_sets
        .iter()
        .position(|(node, value)| *node == content && near(*value, -height))
        .expect("expand must seed the card above the clip before keyframes play");
    assert!(tree.animation_for(content).is_some());
    assert!(index <= tree.anim_sets.len());

    let root = tree.by_label("System").expect("root");
    tree.anim_sets.clear();
    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("collapse")
    ));
    settle(&mut core, &mut tree);
    assert!(
        tree.anim_sets
            .iter()
            .any(|(node, value)| *node == content && value.abs() < 0.001),
        "collapse must seed the card at zero before keyframes play: {:?}",
        tree.anim_sets
    );
}

#[test]
fn slide_finishes_before_hiding_and_ignores_stale_collapse_completion() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Controlled>(|| ()));
    settle(&mut core, &mut tree);

    let content = tree.content_node();
    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("activate")
    ));
    settle(&mut core, &mut tree);
    assert_eq!(
        tree.entry(tree.by_label("System").unwrap()).state.expanded,
        Some(true)
    );
    assert_eq!(tree.style_hidden_count(), 0);
    let expand_animation = tree.animation_for(content).expect("expand slide");
    finish(&mut core, expand_animation, true);
    settle(&mut core, &mut tree);
    assert_eq!(tree.style_hidden_count(), 0);

    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("collapse")
    ));
    settle(&mut core, &mut tree);
    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(false));
    // Collapse keeps the content visible while the slide plays.
    assert_eq!(tree.style_hidden_count(), 0);
    let collapse_animation = tree
        .animation_for(content)
        .filter(|id| *id != expand_animation)
        .expect("collapse slide");
    finish(&mut core, collapse_animation, true);
    settle(&mut core, &mut tree);
    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.style_hidden_count(), 1);
    assert!(near(tree.entry(root).size.unwrap().1, 48.0));

    // Expand, collapse, then re-expand before the collapse finishes: the
    // stale collapse completion must not hide the content.
    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("activate")
    ));
    settle(&mut core, &mut tree);
    let expand_animation = tree.animation_for(content).expect("expand slide");
    finish(&mut core, expand_animation, true);
    settle(&mut core, &mut tree);
    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("collapse")
    ));
    settle(&mut core, &mut tree);
    let stale_collapse = tree
        .animation_for(content)
        .filter(|id| *id != expand_animation)
        .expect("collapse slide");
    let root = tree.by_label("System").expect("root");
    assert!(core.component_event(
        root,
        EventKind::AccessibilityAction,
        &action_payload("activate")
    ));
    settle(&mut core, &mut tree);
    let reexpand_animation = tree
        .animation_for(content)
        .filter(|id| *id != stale_collapse)
        .expect("re-expand slide");
    finish(&mut core, stale_collapse, true);
    settle(&mut core, &mut tree);
    assert_eq!(tree.style_hidden_count(), 0, "stale collapse hid content");
    let root = tree.by_label("System").expect("root");
    assert_eq!(tree.entry(root).state.expanded, Some(true));
    finish(&mut core, reexpand_animation, true);
    settle(&mut core, &mut tree);
    assert_eq!(tree.style_hidden_count(), 0);
}
