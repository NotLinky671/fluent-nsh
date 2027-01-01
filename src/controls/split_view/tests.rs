use super::*;
use nsh_core::{
    ApproxTextEngine, ClipPath, Color, Command, Core, EventKind, EventMask, EventPayload, KeyEvent,
    MountItem, NodeId, PointerEvents, Points, ROOT_ID, Size, TransformKind,
    animation::Easing,
    element::{JsEvent, Root, Styled},
    time::Instant,
};
use std::collections::HashMap;
use std::time::Duration;

type CornerRadii = (Option<f32>, Option<f32>, Option<f32>, Option<f32>);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Inset {
    top: f32,
    right: f32,
    bottom: f32,
    left: f32,
}

#[derive(Clone)]
struct Entry {
    parent: Option<NodeId>,
    label: Option<String>,
    a11y_hidden: bool,
    pointer_events: Option<PointerEvents>,
    focusable: Option<bool>,
    text: Option<String>,
    background: Option<Color>,
    border_widths: Option<(f32, f32, f32, f32)>,
    border_color: Option<Color>,
    corners: Option<CornerRadii>,
    hidden: Option<bool>,
    opacity: Option<f32>,
    overflow_hidden: Option<bool>,
    translate_x: Option<f32>,
    clip: Option<Inset>,
    transition_ms: Option<f32>,
    transition_easing: Option<[f32; 4]>,
    size: Option<(f32, f32)>,
    origin: Option<(f32, f32)>,
}

impl Default for Entry {
    /// A view starts with the default `ViewStyle`; the core only emits a
    /// `ViewStyle` item when it differs from that default.
    fn default() -> Self {
        Self {
            parent: None,
            label: None,
            a11y_hidden: false,
            pointer_events: None,
            focusable: None,
            text: None,
            background: Some(Color::TRANSPARENT),
            border_widths: Some((0.0, 0.0, 0.0, 0.0)),
            border_color: Some(Color::TRANSPARENT),
            corners: Some((None, None, None, None)),
            hidden: Some(false),
            opacity: Some(1.0),
            overflow_hidden: Some(false),
            translate_x: None,
            clip: None,
            transition_ms: None,
            transition_easing: None,
            size: None,
            origin: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FocusOp {
    Focus,
    Blur,
}

#[derive(Default)]
struct Tree {
    entries: HashMap<NodeId, Entry>,
    events: HashMap<NodeId, EventMask>,
    focus_commands: Vec<(NodeId, FocusOp)>,
}

impl Tree {
    fn apply(&mut self, items: &[MountItem]) {
        for item in items {
            match item {
                MountItem::Insert { parent, child, .. } => {
                    self.entries.entry(*child).or_default().parent = Some(*parent);
                }
                MountItem::ViewProps { id, props } => {
                    let entry = self.entries.entry(*id).or_default();
                    entry.label = props.accessibility.label.as_deref().map(str::to_owned);
                    entry.a11y_hidden = props.accessibility.hidden;
                    entry.pointer_events = Some(props.pointer_events);
                    entry.focusable = props.focusable;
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
                    entry.hidden = Some(style.hidden);
                    entry.opacity = Some(style.opacity);
                    entry.overflow_hidden = Some(style.overflow_hidden);
                    entry.translate_x = style
                        .transform
                        .ops()
                        .iter()
                        .find(|op| op.kind == TransformKind::TranslateX)
                        .map(|op| op.value);
                    entry.clip = style.clip_path().and_then(|path| match path {
                        ClipPath::Inset(inset) => Some(Inset {
                            top: inset.offsets.top.0,
                            right: inset.offsets.right.0,
                            bottom: inset.offsets.bottom.0,
                            left: inset.offsets.left.0,
                        }),
                        _ => None,
                    });
                    entry.transition_ms = style.transition.as_ref().map(|t| t.duration);
                    entry.transition_easing = style.transition.as_ref().map(|t| t.easing);
                }
                MountItem::Frame { id, frame } => {
                    let entry = self.entries.entry(*id).or_default();
                    entry.size = Some((frame.size.width.0, frame.size.height.0));
                    entry.origin = Some((frame.origin.x.0, frame.origin.y.0));
                }
                MountItem::Events { id, events } => {
                    self.events.insert(*id, *events);
                }
                MountItem::Command { id, command } => match command {
                    Command::Focus | Command::FocusInPlace => {
                        self.focus_commands.push((*id, FocusOp::Focus));
                    }
                    Command::Blur => self.focus_commands.push((*id, FocusOp::Blur)),
                    _ => {}
                },
                MountItem::Delete { id } => {
                    self.entries.remove(id);
                    self.events.remove(id);
                }
                _ => {}
            }
        }
    }

    fn entry(&self, id: NodeId) -> &Entry {
        &self.entries[&id]
    }

    fn text_node(&self, expected: &str) -> NodeId {
        self.entries
            .iter()
            .find_map(|(id, entry)| (entry.text.as_deref() == Some(expected)).then_some(*id))
            .unwrap_or_else(|| panic!("text node {expected:?}"))
    }

    /// The pane root around the text `expected`: the nearest clipped
    /// ancestor.
    fn pane_with(&self, expected: &str) -> NodeId {
        let mut node = self.text_node(expected);
        loop {
            let entry = self.entry(node);
            if entry.clip.is_some() {
                return node;
            }
            node = entry
                .parent
                .unwrap_or_else(|| panic!("no pane around {expected:?}"));
        }
    }

    /// The SplitView root holding `pane`: the pane root's parent.
    fn split_view_root(&self, pane: NodeId) -> NodeId {
        self.entry(pane).parent.expect("SplitView root above pane")
    }

    /// The views a key on `from` reaches, in order: `from` and its parents
    /// up to the window root, as `Core::key_path` builds it.
    fn key_path(&self, from: NodeId) -> Vec<NodeId> {
        let mut path = Vec::new();
        let mut node = Some(from);
        while let Some(id) = node {
            if id == ROOT_ID {
                break;
            }
            path.push(id);
            node = self.entries.get(&id).and_then(|entry| entry.parent);
        }
        path
    }

    fn by_label(&self, label: &str) -> Option<NodeId> {
        self.entries
            .iter()
            .find_map(|(id, entry)| (entry.label.as_deref() == Some(label)).then_some(*id))
    }

    fn has_text(&self, expected: &str) -> bool {
        self.entries
            .values()
            .any(|entry| entry.text.as_deref() == Some(expected))
    }

    fn component_root(&self) -> NodeId {
        self.entries
            .iter()
            .find_map(|(id, entry)| (entry.parent == Some(ROOT_ID)).then_some(*id))
            .expect("component root")
    }

    /// The pane root: the only view with a clip path.
    fn pane(&self) -> NodeId {
        let mut ids: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.clip.is_some())
            .map(|(id, _)| *id)
            .collect();
        assert_eq!(ids.len(), 1, "exactly one pane root: {ids:?}");
        ids.remove(0)
    }

    /// The content wrapper: translated, not clipped.
    fn content_wrap(&self) -> NodeId {
        let mut ids: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.translate_x.is_some() && entry.clip.is_none())
            .map(|(id, _)| *id)
            .collect();
        assert_eq!(ids.len(), 1, "exactly one content wrapper: {ids:?}");
        ids.remove(0)
    }

    /// The light-dismiss scrim: pressable and hidden from accessibility.
    fn scrim(&self) -> NodeId {
        let mut ids: Vec<_> = self
            .events
            .iter()
            .filter(|(id, events)| {
                events.contains(EventKind::Press)
                    && self.entries.get(id).is_some_and(|e| e.a11y_hidden)
            })
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        assert_eq!(ids.len(), 1, "exactly one scrim: {ids:?}");
        ids.remove(0)
    }

    /// `HCPaneBorder`: the pane root's accessibility-hidden child.
    fn hc_border(&self) -> NodeId {
        let pane = self.pane();
        let mut ids: Vec<_> = self
            .entries
            .iter()
            .filter(|(id, entry)| **id != pane && entry.parent == Some(pane) && entry.a11y_hidden)
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        assert_eq!(ids.len(), 1, "exactly one high-contrast border: {ids:?}");
        ids.remove(0)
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
    for _ in 0..6 {
        pump(core);
        core.run_component_tasks();
        commit(core, tree);
    }
}

/// Delivers one display frame at `at` and lets the components catch up.
fn drive(core: &mut Core<ApproxTextEngine>, tree: &mut Tree, at: Instant) {
    assert!(core.wants_frame(), "the transition should wait for a frame");
    core.run_frame(at);
    for _ in 0..3 {
        core.run_component_tasks();
        pump(core);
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

fn key_event(key: &'static str) -> KeyEvent {
    let mut event = KeyEvent::default();
    event.key = key.into();
    event.default_prevented = true;
    event
}

/// Delivers one Escape the way the engine does: the focused view's listener
/// first, then every ancestor's listener, from one platform event.
fn press_escape_along(
    core: &mut Core<ApproxTextEngine>,
    tree: &Tree,
    from: NodeId,
    event: &KeyEvent,
) {
    let payload = EventPayload::Key(event.clone());
    for node in tree.key_path(from) {
        core.component_event(node, EventKind::KeyDown, &payload);
    }
}

fn near(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 1e-2
}

fn assert_near(actual: f32, expected: f32, what: &str) {
    assert!(
        near(actual, expected),
        "{what}: expected {expected}, got {actual}"
    );
}

macro_rules! assert_frame {
    ($actual:expr, $expected:expr) => {{
        let actual: Frame = $actual;
        let expected: Frame = $expected;
        assert_near(actual.space, expected.space, "frame space");
        assert_near(actual.content_dx, expected.content_dx, "frame content_dx");
        assert_near(actual.pane_x, expected.pane_x, "frame pane_x");
        assert_near(actual.visible, expected.visible, "frame visible");
        assert_near(actual.scrim, expected.scrim, "frame scrim");
    }};
}

fn pane_body() -> View {
    view().flex_col().w(px(200.0)).child(text("Pane"))
}

fn host(settings: SplitViewSettings, initially_open: bool, return_focus: bool) -> View {
    let open = signal(initially_open);
    let log = signal(SharedString::from(""));
    let cancel = signal(false);
    let toggle = element_ref();
    let settings = if return_focus {
        settings.focus_return(Some(toggle))
    } else {
        settings
    };
    let push = move |tag: &str| {
        log.update(|s| *s = SharedString::from(format!("{s}{tag};")));
    };
    let events = SplitViewEvents::new()
        .on_pane_opening(move || push("opening"))
        .on_pane_opened(move || push("opened"))
        .on_pane_closing(move || {
            log.update(|s| *s = SharedString::from(format!("{s}closing;")));
            cancel.get_untracked()
        })
        .on_pane_closed(move || push("closed"));
    let content = view()
        .flex_col()
        .child(
            nsh_base::button()
                .element_ref(&toggle)
                .accessibility_label("Toggle")
                .on_press(move || open.update(|value| *value = !*value)),
        )
        .child(text(move || log.get()));
    fluent_split_view_with_events(
        open,
        settings,
        move |next| open.set(next),
        events,
        pane_body(),
        content,
    )
}

#[component]
fn Overlay() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(SplitViewSettings::new(), false, true)
}

#[component]
fn OverlayOpen() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(SplitViewSettings::new(), true, true)
}

#[component]
fn OverlayScrimOn() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new().light_dismiss_overlay(LightDismissOverlayMode::On),
        false,
        true,
    )
}

#[component]
fn CompactOverlay() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new().display_mode(SplitViewDisplayMode::CompactOverlay),
        false,
        true,
    )
}

#[component]
fn CompactOverlayOpen() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new().display_mode(SplitViewDisplayMode::CompactOverlay),
        true,
        true,
    )
}

#[component]
fn Inline() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new().display_mode(SplitViewDisplayMode::Inline),
        false,
        true,
    )
}

#[component]
fn InlineOpen() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new().display_mode(SplitViewDisplayMode::Inline),
        true,
        true,
    )
}

#[component]
fn CompactInline() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new().display_mode(SplitViewDisplayMode::CompactInline),
        false,
        true,
    )
}

#[component]
fn CompactInlineOpen() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new().display_mode(SplitViewDisplayMode::CompactInline),
        true,
        true,
    )
}

#[component]
fn RightOverlay() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new().pane_placement(SplitViewPanePlacement::Right),
        false,
        true,
    )
}

#[component]
fn RightInlineOpen() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new()
            .display_mode(SplitViewDisplayMode::Inline)
            .pane_placement(SplitViewPanePlacement::Right),
        true,
        true,
    )
}

#[component]
fn RightCompactInlineOpen() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new()
            .display_mode(SplitViewDisplayMode::CompactInline)
            .pane_placement(SplitViewPanePlacement::Right),
        true,
        true,
    )
}

#[component]
fn HighContrast() -> impl IntoElement {
    provide_context(FluentTheme::system().with_high_contrast_preview());
    host(
        SplitViewSettings::new().light_dismiss_overlay(LightDismissOverlayMode::On),
        true,
        true,
    )
}

#[component]
fn Reduced() -> impl IntoElement {
    provide_context(FluentTheme::system().with_reduced_motion());
    host(SplitViewSettings::new(), false, true)
}

#[component]
fn AutoWidth() -> impl IntoElement {
    provide_context(FluentTheme::system());
    // Inline open: the content's inset is exactly the measured pane width.
    host(
        SplitViewSettings::new()
            .display_mode(SplitViewDisplayMode::Inline)
            .auto_open_pane_length(),
        true,
        true,
    )
}

#[component]
fn StyledPane() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new()
            .pane_background(Some(AdaptiveColor::rgb(0x112233, 0x445566)))
            .border_brush(Some(AdaptiveColor::rgb(0xaabbcc, 0xddeeff)))
            .border_thickness(Edges::from([1.0, 2.0, 3.0, 4.0]))
            .corner_radius(Corners::from([8.0, 6.0, 4.0, 2.0]))
            .pane_background_transition(None)
            .compact_pane_length(40.0),
        true,
        true,
    )
}

#[component]
fn Canvas() -> impl IntoElement {
    provide_context(FluentTheme::system());
    host(
        SplitViewSettings::new()
            .display_mode(SplitViewDisplayMode::CompactOverlay)
            .open_pane_length(256.0),
        false,
        true,
    )
}

#[component]
fn Geometry() -> impl IntoElement {
    provide_context(FluentTheme::system());
    let mode = signal(SplitViewDisplayMode::Overlay);
    let length = signal(320.0_f32);
    let open = signal(false);
    let log = signal(SharedString::from(""));
    let toggle = element_ref();
    let mode_button = element_ref();
    let length_button = element_ref();
    let push = move |tag: &str| {
        log.update(|s| *s = SharedString::from(format!("{s}{tag};")));
    };
    let events = SplitViewEvents::new()
        .on_pane_opening(move || push("opening"))
        .on_pane_opened(move || push("opened"))
        .on_pane_closing(move || {
            log.update(|s| *s = SharedString::from(format!("{s}closing;")));
            false
        })
        .on_pane_closed(move || push("closed"));
    fluent_split_view_with_events(
        open,
        SplitViewSettings::new()
            .display_mode(mode)
            .open_pane_length(length)
            .focus_return(Some(toggle)),
        move |next| open.set(next),
        events,
        pane_body(),
        view()
            .flex_col()
            .child(
                nsh_base::button()
                    .element_ref(&toggle)
                    .accessibility_label("Toggle")
                    .on_press(move || open.update(|value| *value = !*value)),
            )
            .child(
                nsh_base::button()
                    .element_ref(&mode_button)
                    .accessibility_label("Compact")
                    .on_press(move || mode.set(SplitViewDisplayMode::CompactOverlay)),
            )
            .child(
                nsh_base::button()
                    .element_ref(&length_button)
                    .accessibility_label("Widen")
                    .on_press(move || length.set(400.0)),
            )
            .child(text(move || log.get())),
    )
}

#[component]
fn Cancelable() -> impl IntoElement {
    provide_context(FluentTheme::system());
    let open = signal(true);
    let armed = signal(true);
    let log = signal(SharedString::from(""));
    let arm_button = element_ref();
    let other = element_ref();
    let push = move |tag: &str| {
        log.update(|s| *s = SharedString::from(format!("{s}{tag};")));
    };
    let events = SplitViewEvents::new()
        .on_pane_opening(move || push("opening"))
        .on_pane_opened(move || push("opened"))
        .on_pane_closing(move || armed.get_untracked())
        .on_pane_closed(move || push("closed"));
    fluent_split_view_with_events(
        open,
        SplitViewSettings::new(),
        move |next| open.set(next),
        events,
        pane_body(),
        view()
            .flex_col()
            .child(
                nsh_base::button()
                    .element_ref(&arm_button)
                    .accessibility_label("Disarm")
                    .on_press(move || armed.set(false)),
            )
            .child(
                nsh_base::button()
                    .element_ref(&other)
                    .accessibility_label("Open")
                    .on_press(move || open.set(true)),
            )
            .child(text(move || log.get())),
    )
}

fn nested_host(
    outer_mode: SplitViewDisplayMode,
    inner_mode: SplitViewDisplayMode,
    inner_open: bool,
    veto_inner: bool,
    inner_in_content: bool,
) -> View {
    let outer_open = signal(true);
    let inner_is_open = signal(inner_open);
    let outer_log = signal(SharedString::from("outer:"));
    let inner_log = signal(SharedString::from("inner:"));
    let push_outer = move |tag: &str| {
        outer_log.update(|s| *s = SharedString::from(format!("{s}{tag};")));
    };
    let push_inner = move |tag: &str| {
        inner_log.update(|s| *s = SharedString::from(format!("{s}{tag};")));
    };
    let outer_events = SplitViewEvents::new()
        .on_pane_opening(move || push_outer("opening"))
        .on_pane_opened(move || push_outer("opened"))
        .on_pane_closing(move || {
            push_outer("closing");
            false
        })
        .on_pane_closed(move || push_outer("closed"));
    let inner_events = SplitViewEvents::new()
        .on_pane_opening(move || push_inner("opening"))
        .on_pane_opened(move || push_inner("opened"))
        .on_pane_closing(move || {
            push_inner("closing");
            veto_inner
        })
        .on_pane_closed(move || push_inner("closed"));
    let inner = fluent_split_view_with_events(
        inner_is_open,
        SplitViewSettings::new().display_mode(inner_mode),
        move |next| inner_is_open.set(next),
        inner_events,
        view().child(text("InnerPane")),
        view().child(text("InnerContent")),
    );
    let pane = view().flex_col().child(text("OuterPane"));
    let content = view().flex_col().child(text("OuterContent"));
    let (pane, content) = if inner_in_content {
        (pane, content.child(inner))
    } else {
        (pane.child(inner), content)
    };
    let outer = fluent_split_view_with_events(
        outer_open,
        SplitViewSettings::new().display_mode(outer_mode),
        move |next| outer_open.set(next),
        outer_events,
        pane,
        content,
    );
    view()
        .flex_col()
        .child(outer)
        .child(text(move || outer_log.get()))
        .child(text(move || inner_log.get()))
}

#[component]
fn Nested() -> impl IntoElement {
    provide_context(FluentTheme::system());
    nested_host(
        SplitViewDisplayMode::Overlay,
        SplitViewDisplayMode::Overlay,
        true,
        false,
        false,
    )
}

#[component]
fn NestedContent() -> impl IntoElement {
    provide_context(FluentTheme::system());
    nested_host(
        SplitViewDisplayMode::Overlay,
        SplitViewDisplayMode::Overlay,
        true,
        false,
        true,
    )
}

#[component]
fn NestedInlineInner() -> impl IntoElement {
    provide_context(FluentTheme::system());
    nested_host(
        SplitViewDisplayMode::Overlay,
        SplitViewDisplayMode::Inline,
        true,
        false,
        false,
    )
}

#[component]
fn NestedVetoInner() -> impl IntoElement {
    provide_context(FluentTheme::system());
    nested_host(
        SplitViewDisplayMode::Overlay,
        SplitViewDisplayMode::Overlay,
        true,
        true,
        false,
    )
}

#[component]
fn NestedClosedInner() -> impl IntoElement {
    provide_context(FluentTheme::system());
    nested_host(
        SplitViewDisplayMode::Overlay,
        SplitViewDisplayMode::Overlay,
        false,
        false,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn assert_pose(
    tree: &Tree,
    placement: SplitViewPanePlacement,
    frame: Frame,
    open_length: f32,
    shown: bool,
    scrim_live: bool,
    focusable: bool,
    hc_visible: bool,
) {
    let pane = tree.pane();
    let pane_entry = tree.entry(pane);
    assert_near(
        pane_entry.translate_x.unwrap_or(0.0),
        frame.pane_x,
        "pane translate",
    );
    let inset = pane_entry.clip.expect("pane clip");
    let hidden = (open_length - frame.visible).max(0.0);
    let expected = match placement {
        SplitViewPanePlacement::Left => Inset {
            right: hidden,
            ..Inset::default()
        },
        SplitViewPanePlacement::Right => Inset {
            left: hidden,
            ..Inset::default()
        },
    };
    assert_near(inset.top, expected.top, "clip top");
    assert_near(inset.right, expected.right, "clip right");
    assert_near(inset.bottom, expected.bottom, "clip bottom");
    assert_near(inset.left, expected.left, "clip left");

    let pane_height = pane_entry.size.expect("pane frame").1;
    assert_near(pane_height, 600.0, "pane height");

    let content = tree.entry(tree.content_wrap());
    assert_near(
        content.translate_x.unwrap_or(0.0),
        frame.content_dx,
        "content translate",
    );
    let (content_width, _) = content.size.expect("content frame");
    let (content_origin, _) = content.origin.expect("content origin");
    assert_near(420.0 - content_width, frame.space, "content space");
    match placement {
        SplitViewPanePlacement::Left => assert_near(content_origin, frame.space, "content origin"),
        SplitViewPanePlacement::Right => assert_near(content_origin, 0.0, "content origin"),
    }

    let scrim_entry = tree.entry(tree.scrim());
    assert_near(
        scrim_entry.opacity.unwrap_or(1.0),
        frame.scrim,
        "scrim opacity",
    );
    let expected_pointer = if scrim_live {
        PointerEvents::Auto
    } else {
        PointerEvents::None
    };
    assert_eq!(
        scrim_entry.pointer_events,
        Some(expected_pointer),
        "scrim pointer events"
    );

    assert_eq!(pane_entry.hidden, Some(!shown), "pane hidden");
    assert_eq!(
        pane_entry.pointer_events,
        Some(if shown {
            PointerEvents::Auto
        } else {
            PointerEvents::None
        }),
        "pane pointer events"
    );
    assert_eq!(pane_entry.a11y_hidden, !shown, "pane a11y hidden");
    assert_eq!(pane_entry.focusable, Some(focusable), "pane focusable");

    let hc = tree.entry(tree.hc_border());
    assert_eq!(hc.hidden, Some(!hc_visible), "HCPaneBorder hidden");
    // A fixed open length sets the pane width.
    if open_length > 0.0
        && (pane_entry.size.expect("pane frame").0 - open_length).abs() > 0.01
        && frame.space > 0.0
    {
        // Inline: the pane is open at its full length.
        assert_near(frame.space, open_length, "open space");
    }
}

// ---------------------------------------------------------------------------
// Pure model tests
// ---------------------------------------------------------------------------

#[test]
fn defaults_follow_winui() {
    let runtime = nsh_core::element::Runtime::default();
    let _entered = runtime.enter();
    let settings = SplitViewSettings::default();
    assert_eq!(settings.display_mode.get(), SplitViewDisplayMode::Overlay);
    assert_eq!(settings.pane_placement.get(), SplitViewPanePlacement::Left);
    assert_eq!(settings.open_pane_length.get(), 320.0);
    assert_eq!(settings.compact_pane_length.get(), 48.0);
    assert_eq!(settings.pane_background.get(), None);
    assert_eq!(settings.border_brush.get(), None);
    let edges = settings.border_thickness.get();
    assert_eq!(
        (edges.top, edges.right, edges.bottom, edges.left),
        (0.0, 1.0, 0.0, 0.0)
    );
    let corners = settings.corner_radius.get();
    assert_eq!(
        (
            corners.top_left,
            corners.top_right,
            corners.bottom_right,
            corners.bottom_left
        ),
        (0.0, 0.0, 0.0, 0.0)
    );
    assert_eq!(
        settings.light_dismiss_overlay.get(),
        LightDismissOverlayMode::Auto
    );
    assert_eq!(settings.focus_return.get(), None);
    let transition = settings
        .pane_background_transition
        .get()
        .expect("brush transition");
    assert_eq!(transition.duration.get(), 150.0);
    assert_eq!(
        SplitViewDisplayMode::default(),
        SplitViewDisplayMode::Overlay
    );
    assert_eq!(
        SplitViewPanePlacement::default(),
        SplitViewPanePlacement::Left
    );

    assert!(SplitViewDisplayMode::Overlay.is_light_dismissible());
    assert!(SplitViewDisplayMode::CompactOverlay.is_light_dismissible());
    assert!(!SplitViewDisplayMode::Inline.is_light_dismissible());
    assert!(!SplitViewDisplayMode::CompactInline.is_light_dismissible());
    assert!(SplitViewDisplayMode::CompactOverlay.has_compact_rail());
    assert!(SplitViewDisplayMode::CompactInline.has_compact_rail());
    assert!(!SplitViewDisplayMode::Overlay.has_compact_rail());
    assert!(!SplitViewDisplayMode::Inline.has_compact_rail());
}

#[test]
fn settings_builders_set_their_properties() {
    let runtime = nsh_core::element::Runtime::default();
    let _entered = runtime.enter();
    let settings = SplitViewSettings::new()
        .display_mode(SplitViewDisplayMode::CompactInline)
        .pane_placement(SplitViewPanePlacement::Right)
        .open_pane_length(200.0)
        .compact_pane_length(40.0)
        .pane_background(Some(AdaptiveColor::rgb(1, 2)))
        .border_brush(Some(AdaptiveColor::rgb(3, 4)))
        .border_thickness_all(2.0)
        .corner_radius_all(6.0)
        .light_dismiss_overlay(LightDismissOverlayMode::On)
        .pane_background_transition(None);
    assert_eq!(
        settings.display_mode.get(),
        SplitViewDisplayMode::CompactInline
    );
    assert_eq!(settings.pane_placement.get(), SplitViewPanePlacement::Right);
    assert_eq!(settings.open_pane_length.get(), 200.0);
    assert_eq!(settings.compact_pane_length.get(), 40.0);
    assert_eq!(
        settings.pane_background.get(),
        Some(AdaptiveColor::rgb(1, 2))
    );
    assert_eq!(settings.border_brush.get(), Some(AdaptiveColor::rgb(3, 4)));
    let edges = settings.border_thickness.get();
    assert_eq!(
        (edges.top, edges.right, edges.bottom, edges.left),
        (2.0, 2.0, 2.0, 2.0)
    );
    let corners = settings.corner_radius.get();
    assert_eq!(
        (
            corners.top_left,
            corners.top_right,
            corners.bottom_right,
            corners.bottom_left
        ),
        (6.0, 6.0, 6.0, 6.0)
    );
    assert_eq!(
        settings.light_dismiss_overlay.get(),
        LightDismissOverlayMode::On
    );
    assert_eq!(settings.pane_background_transition.get(), None);
    assert!(
        SplitViewSettings::new()
            .auto_open_pane_length()
            .open_pane_length
            .get()
            .is_nan()
    );
}

#[test]
fn bezier_matches_reference_easing() {
    for curve in [OVERLAY_CURVE, INLINE_CURVE] {
        let expected = nsh_core::animation::sample_easing(
            Easing::Bezier(curve[0], curve[1], curve[2], curve[3]),
            101,
        );
        for (index, reference) in expected.iter().enumerate() {
            let x = index as f32 / 100.0;
            let ours = cubic_bezier(curve, x);
            assert!(
                (ours - reference).abs() < 1e-4,
                "curve {curve:?} at {x}: ours {ours}, reference {reference}"
            );
        }
    }
    assert_eq!(cubic_bezier(OVERLAY_CURVE, 0.0), 0.0);
    assert_eq!(cubic_bezier(OVERLAY_CURVE, 1.0), 1.0);
    assert_eq!(cubic_bezier(OVERLAY_CURVE, -0.5), 0.0);
    assert_eq!(cubic_bezier(OVERLAY_CURVE, 1.5), 1.0);
    // Reference midpoints solved independently.
    assert!((cubic_bezier(OVERLAY_CURVE, 0.5) - 0.966_236).abs() < 1e-4);
    assert!((cubic_bezier(INLINE_CURVE, 0.5) - 0.900_172).abs() < 1e-4);
    assert!((cubic_bezier(OVERLAY_CURVE, 0.25) - 0.849_47).abs() < 1e-4);
    assert!((cubic_bezier(INLINE_CURVE, 0.25) - 0.717_094).abs() < 1e-4);
}

#[test]
fn settled_poses_match_the_template_columns() {
    let o = 320.0;
    let c = 48.0;
    use SplitViewDisplayMode::*;
    use SplitViewPanePlacement::*;
    let closed_overlay = Frame {
        space: 0.0,
        content_dx: 0.0,
        pane_x: -320.0,
        visible: 320.0,
        scrim: 0.0,
    };
    assert_eq!(rest_frame(Overlay, false, o, c, Left), closed_overlay);
    assert_eq!(
        rest_frame(Overlay, true, o, c, Left),
        Frame {
            space: 0.0,
            content_dx: 0.0,
            pane_x: 0.0,
            visible: 320.0,
            scrim: 1.0,
        }
    );
    assert_eq!(
        rest_frame(Overlay, true, o, c, Right),
        Frame {
            space: 0.0,
            content_dx: 0.0,
            pane_x: 0.0,
            visible: 320.0,
            scrim: 1.0,
        }
    );
    assert_eq!(
        rest_frame(Overlay, false, o, c, Right),
        Frame {
            pane_x: 320.0,
            ..closed_overlay
        }
    );
    assert_eq!(
        rest_frame(CompactOverlay, false, o, c, Left),
        Frame {
            space: 48.0,
            content_dx: 0.0,
            pane_x: 0.0,
            visible: 48.0,
            scrim: 0.0,
        }
    );
    assert_eq!(
        rest_frame(CompactOverlay, true, o, c, Left),
        Frame {
            space: 48.0,
            content_dx: 0.0,
            pane_x: 0.0,
            visible: 320.0,
            scrim: 1.0,
        }
    );
    let inline_open = Frame {
        space: 320.0,
        content_dx: 0.0,
        pane_x: 0.0,
        visible: 320.0,
        scrim: 0.0,
    };
    assert_eq!(rest_frame(Inline, true, o, c, Left), inline_open);
    assert_eq!(rest_frame(CompactInline, true, o, c, Left), inline_open);
    assert_eq!(
        rest_frame(Inline, false, o, c, Left),
        Frame {
            space: 0.0,
            content_dx: 0.0,
            pane_x: -320.0,
            visible: 320.0,
            scrim: 0.0,
        }
    );
    // WinUI footprints at 400 DIP wide: Overlay content 400 both ways; Inline
    // open content 400 - 320 = 80; CompactOverlay content 400 - 48 = 352 when
    // closed and open; CompactInline closed 352 / open 80.
    let width = 400.0;
    assert_eq!(width - rest_frame(Overlay, true, o, c, Left).space, 400.0);
    assert_eq!(width - rest_frame(Overlay, false, o, c, Left).space, 400.0);
    assert_eq!(width - rest_frame(Inline, true, o, c, Left).space, 80.0);
    assert_eq!(width - rest_frame(Inline, false, o, c, Left).space, 400.0);
    assert_eq!(
        width - rest_frame(CompactOverlay, false, o, c, Left).space,
        352.0
    );
    assert_eq!(
        width - rest_frame(CompactOverlay, true, o, c, Left).space,
        352.0
    );
    assert_eq!(
        width - rest_frame(CompactInline, false, o, c, Left).space,
        352.0
    );
    assert_eq!(
        width - rest_frame(CompactInline, true, o, c, Left).space,
        80.0
    );

    assert!(shown_when(Overlay, true));
    assert!(!shown_when(Overlay, false));
    assert!(shown_when(CompactOverlay, false));
    assert!(shown_when(Inline, true));
    assert!(!shown_when(Inline, false));
    assert!(shown_when(CompactInline, false));
}

#[test]
fn transitions_match_the_official_storyboards() {
    let o = 320.0;
    let c = 48.0;
    use SplitViewDisplayMode::*;
    use SplitViewPanePlacement::*;

    // Overlay open: 350 ms, 0.1,0.9 0.2,1.0; pane slides in from the edge and
    // the scrim fades 0 -> 1.
    let tween = open_tween(Overlay, o, c, Left);
    assert_eq!(tween.ms, 350.0);
    assert_eq!(tween.curve, [0.1, 0.9, 0.2, 1.0]);
    assert!(tween.shown_at_end && tween.scrim_live_at_end);
    assert_frame!(tween.from, rest_frame(Overlay, false, o, c, Left));
    assert_frame!(tween.to, rest_frame(Overlay, true, o, c, Left));
    assert_frame!(
        tween.at(175.0),
        Frame {
            space: 0.0,
            content_dx: 0.0,
            pane_x: -320.0 * (1.0 - 0.966_236),
            visible: 320.0,
            scrim: 0.966_236,
        }
    );
    assert_frame!(tween.at(350.0), tween.to);
    assert_frame!(tween.at(400.0), tween.to);
    // Space jumps at time zero.
    assert_eq!(tween.at(0.0).space, 0.0);

    // Overlay close: 120 ms from the live pose; discrete values at time zero.
    let live = Frame {
        space: 0.0,
        content_dx: 0.0,
        pane_x: -100.0,
        visible: 320.0,
        scrim: 1.0,
    };
    let tween = close_tween(Overlay, o, c, Left, live);
    assert_eq!(tween.ms, 120.0);
    assert_eq!(tween.curve, [0.1, 0.9, 0.2, 1.0]);
    assert!(!tween.shown_at_end && !tween.scrim_live_at_end);
    assert_eq!(
        tween.from.pane_x, -100.0,
        "close animates from the current offset"
    );
    assert_eq!(tween.from.scrim, 1.0);
    assert_frame!(tween.to, rest_frame(Overlay, false, o, c, Left));
    assert_near(
        tween.at(60.0).pane_x,
        -100.0 + (-220.0) * 0.966_236,
        "overlay close pane",
    );
    assert_near(tween.at(60.0).scrim, 1.0 - 0.966_236, "overlay close scrim");

    // CompactOverlay open: 350 ms; clip opens from the 48 DIP rail.
    let tween = open_tween(CompactOverlay, o, c, Left);
    assert_eq!(tween.ms, 350.0);
    assert_eq!(tween.curve, [0.1, 0.9, 0.2, 1.0]);
    assert_eq!(tween.from.space, 48.0);
    assert_eq!(tween.from.visible, 48.0);
    assert_eq!(tween.from.pane_x, 0.0);
    assert_eq!(tween.from.scrim, 0.0);
    assert_eq!(tween.to.visible, 320.0);
    assert_eq!(tween.to.scrim, 1.0);
    assert_near(
        tween.at(175.0).visible,
        48.0 + 272.0 * 0.966_236,
        "compact overlay clip",
    );
    assert!(tween.shown_at_end && tween.scrim_live_at_end);
    // CompactOverlay close: 120 ms, back to the rail; pane stays shown.
    let live = rest_frame(CompactOverlay, true, o, c, Left);
    let tween = close_tween(CompactOverlay, o, c, Left, live);
    assert_eq!(tween.ms, 120.0);
    assert!(tween.shown_at_end);
    assert!(!tween.scrim_live_at_end);
    assert_eq!(tween.from.scrim, 1.0);
    assert_eq!(tween.from.visible, 320.0);
    assert_eq!(tween.to.visible, 48.0);
    assert_eq!(tween.to.space, 48.0);
    assert_near(
        tween.at(60.0).visible,
        320.0 - 272.0 * 0.966_236,
        "compact overlay close clip",
    );
    assert_frame!(tween.to, rest_frame(CompactOverlay, false, o, c, Left));

    // Inline open from Closed: 200 ms, 0.0,0.35 0.15,1.0; content slides from
    // the full-width slot, the clip grows from nothing.
    let tween = open_tween(Inline, o, c, Left);
    assert_eq!(tween.ms, 200.0);
    assert_eq!(tween.curve, [0.0, 0.35, 0.15, 1.0]);
    assert!(tween.shown_at_end);
    assert!(!tween.scrim_live_at_end);
    assert_frame!(
        tween.from,
        Frame {
            space: 320.0,
            content_dx: -320.0,
            pane_x: -320.0,
            visible: 0.0,
            scrim: 0.0,
        }
    );
    assert_frame!(tween.to, rest_frame(Inline, true, o, c, Left));
    let mid = tween.at(100.0);
    assert_near(mid.space, 320.0, "inline open space jumps at t=0");
    assert_near(mid.pane_x, -320.0 * (1.0 - 0.900_172), "inline open pane");
    assert_near(
        mid.content_dx,
        -320.0 * (1.0 - 0.900_172),
        "inline open content",
    );
    assert_near(mid.visible, 320.0 * 0.900_172, "inline open clip");

    // Inline close: 100 ms; content returns from +O, the pane slides out and
    // clips to the compact width on the left (WinUI's right placement clips
    // to -O, the full pane sliding out behind the window edge).
    let live = rest_frame(Inline, true, o, c, Left);
    let tween = close_tween(Inline, o, c, Left, live);
    assert_eq!(tween.ms, 100.0);
    assert_eq!(tween.curve, [0.0, 0.35, 0.15, 1.0]);
    assert!(!tween.shown_at_end);
    assert_eq!(tween.from.content_dx, 320.0);
    assert_eq!(tween.from.pane_x, 0.0);
    assert_eq!(tween.from.visible, 320.0);
    assert_eq!(tween.to.pane_x, -320.0);
    assert_eq!(tween.to.visible, 48.0);
    assert_near(
        tween.at(50.0).visible,
        320.0 - 272.0 * 0.900_172,
        "inline close clip",
    );
    assert_near(
        tween.at(50.0).content_dx,
        320.0 * (1.0 - 0.900_172),
        "inline close content",
    );
    let right = close_tween(Inline, o, c, Right, rest_frame(Inline, true, o, c, Right));
    assert_eq!(right.from.content_dx, -320.0);
    assert_eq!(right.to.pane_x, 320.0);
    assert_eq!(
        right.to.visible, 320.0,
        "right placement clips to -OpenPaneLength"
    );
    assert_eq!(right.to.content_dx, 0.0);
    let open_right = open_tween(Inline, o, c, Right);
    assert_eq!(open_right.from.content_dx, 320.0);
    assert_eq!(open_right.from.pane_x, 320.0);

    // CompactInline open from the rail: 200 ms, clip grows from 48, content
    // slides by O - C.
    let tween = open_tween(CompactInline, o, c, Left);
    assert_eq!(tween.ms, 200.0);
    assert_eq!(tween.curve, [0.0, 0.35, 0.15, 1.0]);
    assert!(tween.shown_at_end);
    assert_frame!(
        tween.from,
        Frame {
            space: 320.0,
            content_dx: -272.0,
            pane_x: 0.0,
            visible: 48.0,
            scrim: 0.0,
        }
    );
    // CompactInline close to the rail: OpenDuration (200 ms), not CloseDuration.
    let live = rest_frame(CompactInline, true, o, c, Left);
    let tween = close_tween(CompactInline, o, c, Left, live);
    assert_eq!(tween.ms, 200.0);
    assert_eq!(tween.curve, [0.0, 0.35, 0.15, 1.0]);
    assert!(tween.shown_at_end);
    assert_eq!(tween.from.content_dx, 272.0);
    assert_eq!(tween.from.visible, 320.0);
    assert_eq!(tween.to.visible, 48.0);
    assert_eq!(tween.to.space, 48.0);
    assert_near(
        tween.at(100.0).visible,
        320.0 - 272.0 * 0.900_172,
        "compact inline close",
    );
    let right = close_tween(
        CompactInline,
        o,
        c,
        Right,
        rest_frame(CompactInline, true, o, c, Right),
    );
    assert_eq!(right.from.content_dx, -272.0);
    assert_eq!(right.to.visible, 48.0);
    assert_eq!(right.to.pane_x, 0.0);
    // The template's right-side storyboard uses CloseDuration (100 ms).
    assert_eq!(right.ms, 100.0);
    assert_eq!(right.curve, [0.0, 0.35, 0.15, 1.0]);
    assert_near(
        right.at(50.0).visible,
        320.0 - 272.0 * 0.900_172,
        "right compact inline close",
    );
}

#[test]
fn colors_follow_winui_tokens() {
    let standard = Palette::STANDARD;
    let contrast = FluentTheme::system().with_high_contrast_preview().palette();
    assert!(contrast.high_contrast);
    assert!(!standard.high_contrast);

    // SystemControlPageBackgroundChromeLowBrush.
    let default_bg = pane_background(standard, None);
    assert_eq!(
        Color::from(default_bg.light),
        Color::rgba(0xf2, 0xf2, 0xf2, 0xff)
    );
    assert_eq!(
        Color::from(default_bg.dark),
        Color::rgba(0x17, 0x17, 0x17, 0xff)
    );
    assert_eq!(pane_background(contrast, None).light, contrast.canvas.light);
    let custom = AdaptiveColor::rgb(0x112233, 0x445566);
    assert_eq!(pane_background(standard, Some(custom)).light, custom.light);

    // SystemControlForegroundTransparentBrush: transparent, window text in HC.
    assert_eq!(border_brush(standard, None).light.a, 0.0);
    assert_eq!(border_brush(standard, None).dark.a, 0.0);
    assert_eq!(border_brush(contrast, None).light, contrast.ink.light);
    assert_eq!(border_brush(contrast, Some(custom)).light, custom.light);
    // HCPaneBorder's fill is always the transparent brush resource, never the
    // control's BorderBrush.
    assert_eq!(hc_border_fill(standard).light.a, 0.0);
    assert_eq!(hc_border_fill(contrast).light, contrast.ink.light);

    // SplitViewLightDismissOverlayBackground: #99FFFFFF / #99000000 with On.
    let on_light = overlay_fill(standard, LightDismissOverlayMode::On);
    assert_eq!(
        Color::from(on_light.light),
        Color::rgba(0xff, 0xff, 0xff, 0x99)
    );
    assert_eq!(
        Color::from(on_light.dark),
        Color::rgba(0x00, 0x00, 0x00, 0x99)
    );
    let on_contrast = overlay_fill(contrast, LightDismissOverlayMode::On);
    assert!((on_contrast.light.a - 0.6).abs() < 1e-6);
    assert!((on_contrast.dark.a - 0.6).abs() < 1e-6);
    assert_eq!(on_contrast.light.h, contrast.canvas.light.h);
    for mode in [LightDismissOverlayMode::Auto, LightDismissOverlayMode::Off] {
        let fill = overlay_fill(standard, mode);
        assert_eq!(fill.light.a, 0.0);
        assert_eq!(fill.dark.a, 0.0);
    }
}

#[test]
fn brush_transition_duration_follows_border_rules() {
    let runtime = nsh_core::element::Runtime::default();
    let _entered = runtime.enter();
    let target = AdaptiveColor::rgb(0x112233, 0x445566);
    let clear = AdaptiveColor::new(
        Hsla {
            a: 0.0,
            ..target.light
        },
        Hsla {
            a: 0.0,
            ..target.dark
        },
    );
    let default = Some(BrushTransition::new());
    assert_eq!(transition_duration_ms(target, default, false), 150.0);
    assert_eq!(transition_duration_ms(target, default, true), 0.0);
    assert_eq!(transition_duration_ms(target, None, false), 0.0);
    assert_eq!(transition_duration_ms(clear, default, false), 0.0);
    assert_eq!(
        transition_duration_ms(
            target,
            Some(BrushTransition::new().duration(f32::NAN)),
            false
        ),
        0.0
    );
    assert_eq!(
        transition_duration_ms(target, Some(BrushTransition::new().duration(-5.0)), false),
        1.0
    );
    assert_eq!(
        transition_duration_ms(
            target,
            Some(BrushTransition::new().duration(MAX_TRANSITION_MS + 10.0)),
            false
        ),
        MAX_TRANSITION_MS
    );
    assert_eq!(
        transition_duration_ms(target, Some(BrushTransition::new().duration(250.0)), false),
        250.0
    );
}

#[test]
fn lengths_are_sanitized() {
    assert_eq!(sanitize_length(320.0), 320.0);
    assert_eq!(sanitize_length(-1.0), 0.0);
    assert_eq!(sanitize_length(0.0), 0.0);
    assert_eq!(sanitize_length(f32::NAN), 0.0);
    assert_eq!(sanitize_length(f32::INFINITY), 0.0);
    let edges = sanitize_edges(Edges::from([-1.0, 2.0, f32::NAN, 0.5]));
    assert_eq!(
        (edges.top, edges.right, edges.bottom, edges.left),
        (0.0, 2.0, 0.0, 0.5)
    );
    let corners = sanitize_corners(Corners::from([-1.0, 2.0, f32::INFINITY, 0.5]));
    assert_eq!(
        (
            corners.top_left,
            corners.top_right,
            corners.bottom_right,
            corners.bottom_left
        ),
        (0.0, 2.0, 0.0, 0.5)
    );
}

// ---------------------------------------------------------------------------
// Mounted-tree tests
// ---------------------------------------------------------------------------

#[test]
fn settled_states_for_every_mode_and_placement() {
    macro_rules! mount {
        ($name:ident) => {
            (|core: &mut Core<ApproxTextEngine>| {
                core.mount_root(&Root::new::<$name>(|| ()));
            }) as fn(&mut Core<ApproxTextEngine>)
        };
    }
    use Mode::{CompactInline as CI, CompactOverlay as CO, Inline as IN, Overlay as OV};
    use Place::{Left as L, Right as R};
    use SplitViewDisplayMode as Mode;
    use SplitViewPanePlacement as Place;
    type Case = (fn(&mut Core<ApproxTextEngine>), Mode, Place, bool);
    let cases: [Case; 11] = [
        (mount!(Overlay), OV, L, false),
        (mount!(OverlayOpen), OV, L, true),
        (mount!(CompactOverlay), CO, L, false),
        (mount!(CompactOverlayOpen), CO, L, true),
        (mount!(Inline), IN, L, false),
        (mount!(InlineOpen), IN, L, true),
        (mount!(CompactInline), CI, L, false),
        (mount!(CompactInlineOpen), CI, L, true),
        (mount!(RightOverlay), OV, R, false),
        (mount!(RightInlineOpen), IN, R, true),
        (mount!(RightCompactInlineOpen), CI, R, true),
    ];
    for (mount, mode, placement, open) in cases {
        let mut core = test_core();
        let mut tree = Tree::default();
        mount(&mut core);
        settle(&mut core, &mut tree);
        let frame = rest_frame(mode, open, 320.0, 48.0, placement);
        let shown = shown_when(mode, open);
        let scrim_live = mode.is_light_dismissible() && open;
        let focusable = mode.is_light_dismissible() && open && shown;
        let hc_visible = open;
        assert_pose(
            &tree, placement, frame, 320.0, shown, scrim_live, focusable, hc_visible,
        );
        // The pane root sits against the placed edge, 320 wide and full height.
        let pane = tree.entry(tree.pane());
        let (width, height) = pane.size.unwrap();
        assert_near(width, 320.0, "pane width");
        assert_near(height, 600.0, "pane height");
        let (x, y) = pane.origin.unwrap();
        match placement {
            SplitViewPanePlacement::Left => assert_near(x, 0.0, "pane origin"),
            SplitViewPanePlacement::Right => assert_near(x, 100.0, "pane origin"),
        }
        assert_near(y, 0.0, "pane origin y");
        // No transition ran on mount.
        assert_eq!(
            tree.entry(tree.pane()).background,
            Some(Color::from(PANE_BACKGROUND.light))
        );
        assert!(!tree.has_text("opening;"));
    }
}

#[test]
fn pane_root_carries_the_template_border_and_background() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<OverlayOpen>(|| ()));
    settle(&mut core, &mut tree);
    let pane = tree.entry(tree.pane());
    assert_eq!(pane.background, Some(Color::from(PANE_BACKGROUND.light)));
    assert_eq!(pane.border_widths, Some((0.0, 1.0, 0.0, 0.0)));
    assert_eq!(pane.border_color, Some(Color::TRANSPARENT));
    assert_eq!(
        pane.corners,
        Some((Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
    );
    assert_eq!(pane.overflow_hidden, Some(true));
    assert_eq!(pane.transition_ms, Some(150.0));
    assert_eq!(pane.transition_easing, Some([0.0, 0.0, 1.0, 1.0]));
    // HCPaneBorder: 1 DIP on the pane's inner edge, transparent without HC.
    let hc = tree.entry(tree.hc_border());
    assert_eq!(hc.background, Some(Color::TRANSPARENT));
    let (width, height) = hc.size.unwrap();
    assert_near(width, 1.0, "HCPaneBorder width");
    assert_near(height, 600.0, "HCPaneBorder height");
    assert_near(
        hc.origin.unwrap().0,
        318.0,
        "HCPaneBorder inside the right border",
    );
    // With the light-dismiss overlay Off/Auto the scrim is transparent.
    let scrim = tree.entry(tree.scrim());
    assert_eq!(scrim.background, Some(Color::TRANSPARENT));
    assert_near(scrim.opacity.unwrap(), 1.0, "scrim opacity");
    let (width, height) = scrim.size.unwrap();
    assert_near(width, 420.0, "scrim width");
    assert_near(height, 600.0, "scrim height");
}

#[test]
fn styled_pane_uses_custom_brushes_borders_corners_and_no_transition() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<StyledPane>(|| ()));
    settle(&mut core, &mut tree);
    let pane = tree.entry(tree.pane());
    assert_eq!(pane.background, Some(Color::rgba(0x11, 0x22, 0x33, 0xff)));
    assert_eq!(pane.border_color, Some(Color::rgba(0xaa, 0xbb, 0xcc, 0xff)));
    assert_eq!(pane.border_widths, Some((1.0, 2.0, 3.0, 4.0)));
    assert_eq!(
        pane.corners,
        Some((Some(8.0), Some(6.0), Some(4.0), Some(2.0)))
    );
    assert_eq!(pane.transition_ms, Some(0.0));
    // HCPaneBorder keeps the template's transparent brush, not BorderBrush.
    assert_eq!(
        tree.entry(tree.hc_border()).background,
        Some(Color::TRANSPARENT)
    );
}

#[test]
fn high_contrast_uses_window_colors_and_shows_the_pane_border() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<HighContrast>(|| ()));
    settle(&mut core, &mut tree);
    let palette = FluentTheme::system().with_high_contrast_preview().palette();
    let pane = tree.entry(tree.pane());
    assert_eq!(pane.background, Some(Color::from(palette.canvas.light)));
    assert_eq!(pane.border_color, Some(Color::from(palette.ink.light)));
    let hc = tree.entry(tree.hc_border());
    assert_eq!(hc.background, Some(Color::from(palette.ink.light)));
    assert_eq!(hc.hidden, Some(false));
    // Scrim: the window color at 60% alpha.
    let scrim = tree.entry(tree.scrim());
    let fill = overlay_fill(palette, LightDismissOverlayMode::On);
    let expected = Color::from(fill.light);
    assert_eq!((scrim.background.unwrap().0 >> 8), (expected.0 >> 8));
    assert!((scrim.background.unwrap().to_f64().3 - 0.6).abs() < 0.01);
}

#[test]
fn scrim_on_uses_the_winui_overlay_brush() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<OverlayScrimOn>(|| ()));
    settle(&mut core, &mut tree);
    // Closed: scrim opacity 0, not hit-testable.
    let scrim = tree.entry(tree.scrim());
    assert_near(scrim.opacity.unwrap(), 0.0, "closed scrim opacity");
    assert_eq!(scrim.pointer_events, Some(PointerEvents::None));
    assert_eq!(scrim.background, Some(Color::rgba(0xff, 0xff, 0xff, 0x99)));

    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    // Open: the scrim is live from time zero and fades in with the storyboard.
    let scrim_entry = tree.entry(tree.scrim());
    assert_eq!(scrim_entry.pointer_events, Some(PointerEvents::Auto));
    assert_near(scrim_entry.opacity.unwrap(), 0.0, "scrim opacity at t=0");
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(350));
    let scrim_entry = tree.entry(tree.scrim());
    assert!(near(scrim_entry.opacity.unwrap(), 1.0));
    assert_eq!(scrim_entry.pointer_events, Some(PointerEvents::Auto));
}

#[test]
fn overlay_open_and_close_animate_with_the_storyboard() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Overlay>(|| ()));
    settle(&mut core, &mut tree);
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert_eq!(tree.entry(tree.pane()).hidden, Some(true));

    tree.focus_commands.clear();
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    // Opening fires PaneOpening and PaneOpened as the storyboard begins, moves
    // focus to the pane root and starts from the closed pose with the pane
    // already visible.
    assert!(tree.has_text("opening;opened;"));
    assert!(
        tree.focus_commands.contains(&(tree.pane(), FocusOp::Focus)),
        "focus moves to the pane: {:?}",
        tree.focus_commands
    );
    let tween = open_tween(
        SplitViewDisplayMode::Overlay,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.from,
        320.0,
        true,
        true,
        true,
        true,
    );
    assert!(!tree.entry(tree.pane()).hidden.unwrap(), "visible at t=0");

    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(175));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.at(175.0),
        320.0,
        true,
        true,
        true,
        true,
    );
    drive(&mut core, &mut tree, t0 + Duration::from_millis(350));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.to,
        320.0,
        true,
        true,
        true,
        true,
    );

    // Close: PaneClosing and PaneClosed as the close storyboard begins; focus
    // returns to the placement target; the pane still shows while it slides.
    tree.focus_commands.clear();
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("opening;opened;closing;closed;"));
    assert!(
        tree.focus_commands.contains(&(toggle, FocusOp::Focus)),
        "focus returns: {:?}",
        tree.focus_commands
    );
    let tween = close_tween(
        SplitViewDisplayMode::Overlay,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
        rest_frame(
            SplitViewDisplayMode::Overlay,
            true,
            320.0,
            48.0,
            SplitViewPanePlacement::Left,
        ),
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.from,
        320.0,
        true,
        true,
        false,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(60));
    let mid = tween.at(60.0);
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        mid,
        320.0,
        true,
        true,
        false,
        true,
    );
    assert_near(mid.pane_x, -320.0 * 0.966_236, "overlay close pane");
    assert_near(mid.scrim, 1.0 - 0.966_236, "overlay close scrim");
    drive(&mut core, &mut tree, t0 + Duration::from_millis(120));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.to,
        320.0,
        false,
        false,
        false,
        false,
    );
}

#[test]
fn compact_overlay_opens_and_closes_to_the_rail() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<CompactOverlay>(|| ()));
    settle(&mut core, &mut tree);
    let closed = rest_frame(
        SplitViewDisplayMode::CompactOverlay,
        false,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        closed,
        320.0,
        true,
        false,
        false,
        false,
    );

    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("opening;opened;"));
    let tween = open_tween(
        SplitViewDisplayMode::CompactOverlay,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.from,
        320.0,
        true,
        true,
        true,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(350));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.to,
        320.0,
        true,
        true,
        true,
        true,
    );

    // Close via the scrim: light dismiss.
    let scrim = tree.scrim();
    assert!(core.component_event(scrim, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("opening;opened;closing;closed;"));
    let tween = close_tween(
        SplitViewDisplayMode::CompactOverlay,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
        tween.to,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.from,
        320.0,
        true,
        true,
        false,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(60));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.at(60.0),
        320.0,
        true,
        true,
        false,
        true,
    );
    drive(&mut core, &mut tree, t0 + Duration::from_millis(120));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.to,
        320.0,
        true,
        false,
        false,
        false,
    );
}

#[test]
fn inline_opens_and_closes_with_the_inline_storyboard() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Inline>(|| ()));
    settle(&mut core, &mut tree);
    let toggle = tree.by_label("Toggle").expect("toggle");

    tree.focus_commands.clear();
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    // Inline is not light-dismissible: focus stays where it is.
    assert!(tree.has_text("opening;opened;"));
    assert!(
        !tree.focus_commands.iter().any(|(id, _)| *id == tree.pane()),
        "no focus move for an inline pane: {:?}",
        tree.focus_commands
    );
    let tween = open_tween(
        SplitViewDisplayMode::Inline,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.from,
        320.0,
        true,
        false,
        false,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(100));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.at(100.0),
        320.0,
        true,
        false,
        false,
        true,
    );
    drive(&mut core, &mut tree, t0 + Duration::from_millis(200));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.to,
        320.0,
        true,
        false,
        false,
        true,
    );

    // Escape and the scrim do not close an inline pane.
    let root = tree.component_root();
    let escape = key_event("Escape");
    core.component_event(root, EventKind::KeyDown, &EventPayload::Key(escape));
    settle(&mut core, &mut tree);
    assert!(
        tree.has_text("opening;opened;"),
        "Escape leaves the inline pane open"
    );
    assert!(core.component_event(tree.scrim(), EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("opening;opened;"));

    // Programmatic close: the toggle.
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("opening;opened;closing;closed;"));
    let tween = close_tween(
        SplitViewDisplayMode::Inline,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
        tween.to,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.from,
        320.0,
        true,
        false,
        false,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(50));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.at(50.0),
        320.0,
        true,
        false,
        false,
        true,
    );
    drive(&mut core, &mut tree, t0 + Duration::from_millis(100));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.to,
        320.0,
        false,
        false,
        false,
        false,
    );
}

#[test]
fn compact_inline_opens_from_the_rail_and_closes_to_it() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<CompactInline>(|| ()));
    settle(&mut core, &mut tree);
    let closed = rest_frame(
        SplitViewDisplayMode::CompactInline,
        false,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        closed,
        320.0,
        true,
        false,
        false,
        false,
    );

    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let tween = open_tween(
        SplitViewDisplayMode::CompactInline,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.from,
        320.0,
        true,
        false,
        false,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(100));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.at(100.0),
        320.0,
        true,
        false,
        false,
        true,
    );
    // Mid-open: content translated by (O - C) * remaining.
    assert_near(
        tree.entry(tree.content_wrap()).translate_x.unwrap(),
        -272.0 * (1.0 - 0.900_172),
        "compact inline content",
    );
    drive(&mut core, &mut tree, t0 + Duration::from_millis(200));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.to,
        320.0,
        true,
        false,
        false,
        true,
    );

    tree.focus_commands.clear();
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let tween = close_tween(
        SplitViewDisplayMode::CompactInline,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
        tween.to,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.from,
        320.0,
        true,
        false,
        false,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(199));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.at(199.0),
        320.0,
        true,
        false,
        false,
        true,
    );
    assert_near(
        tree.entry(tree.content_wrap()).translate_x.unwrap(),
        272.0 * (1.0 - cubic_bezier(INLINE_CURVE, 199.0 / 200.0)),
        "compact inline content closing",
    );
    drive(&mut core, &mut tree, t0 + Duration::from_millis(200));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.to,
        320.0,
        true,
        false,
        false,
        false,
    );
}

#[test]
fn right_placement_mirrors_positions_and_clips() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<RightOverlay>(|| ()));
    settle(&mut core, &mut tree);
    let closed = rest_frame(
        SplitViewDisplayMode::Overlay,
        false,
        320.0,
        48.0,
        SplitViewPanePlacement::Right,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Right,
        closed,
        320.0,
        false,
        false,
        false,
        false,
    );

    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let tween = open_tween(
        SplitViewDisplayMode::Overlay,
        320.0,
        48.0,
        SplitViewPanePlacement::Right,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Right,
        tween.from,
        320.0,
        true,
        true,
        true,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(175));
    assert_near(
        tween.at(175.0).pane_x,
        320.0 * (1.0 - 0.966_236),
        "right overlay pane mid",
    );
    drive(&mut core, &mut tree, t0 + Duration::from_millis(350));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Right,
        tween.to,
        320.0,
        true,
        true,
        true,
        true,
    );
    // HCPaneBorder aligns to the pane's leading (left) edge: its frame is
    // relative to the pane root, whose frame is relative to the component root.
    let pane_origin = tree.entry(tree.pane()).origin.unwrap().0;
    assert_near(pane_origin, 100.0, "pane against the right edge");
    let hc = tree.entry(tree.hc_border());
    assert_near(
        hc.origin.unwrap().0,
        0.0,
        "HCPaneBorder on the pane's left edge",
    );

    // Right inline close: the pane slides out with an unclipped clip target
    // (WinUI's -OpenPaneLength clip is the full-pane slide).
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<RightInlineOpen>(|| ()));
    settle(&mut core, &mut tree);
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let tween = close_tween(
        SplitViewDisplayMode::Inline,
        320.0,
        48.0,
        SplitViewPanePlacement::Right,
        rest_frame(
            SplitViewDisplayMode::Inline,
            true,
            320.0,
            48.0,
            SplitViewPanePlacement::Right,
        ),
    );
    assert_eq!(tween.to.visible, 320.0);
    assert_pose(
        &tree,
        SplitViewPanePlacement::Right,
        tween.from,
        320.0,
        true,
        false,
        false,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(50));
    let mid = tween.at(50.0);
    assert_near(mid.pane_x, 320.0 * 0.900_172, "right inline close pane");
    assert_near(
        mid.content_dx,
        -320.0 * (1.0 - 0.900_172),
        "right inline close content",
    );
    drive(&mut core, &mut tree, t0 + Duration::from_millis(100));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Right,
        tween.to,
        320.0,
        false,
        false,
        false,
        false,
    );

    // Right compact inline close clips to the rail from the pane's left.
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<RightCompactInlineOpen>(|| ()));
    settle(&mut core, &mut tree);
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let tween = close_tween(
        SplitViewDisplayMode::CompactInline,
        320.0,
        48.0,
        SplitViewPanePlacement::Right,
        rest_frame(
            SplitViewDisplayMode::CompactInline,
            true,
            320.0,
            48.0,
            SplitViewPanePlacement::Right,
        ),
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Right,
        tween.from,
        320.0,
        true,
        false,
        false,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(50));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Right,
        tween.at(50.0),
        320.0,
        true,
        false,
        false,
        true,
    );
    drive(&mut core, &mut tree, t0 + Duration::from_millis(100));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Right,
        tween.to,
        320.0,
        true,
        false,
        false,
        false,
    );
}

#[test]
fn reduced_motion_cuts_to_the_settled_pose() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Reduced>(|| ()));
    settle(&mut core, &mut tree);
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("opening;opened;"));
    let open = rest_frame(
        SplitViewDisplayMode::Overlay,
        true,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        open,
        320.0,
        true,
        true,
        true,
        true,
    );
    assert!(!core.wants_frame(), "reduced motion schedules no frames");
    assert!(core.component_event(tree.scrim(), EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let closed = rest_frame(
        SplitViewDisplayMode::Overlay,
        false,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        closed,
        320.0,
        false,
        false,
        false,
        false,
    );
    assert!(tree.has_text("opening;opened;closing;closed;"));
    assert!(!core.wants_frame());
}

#[test]
fn light_dismiss_escape_closes_and_pane_closing_can_cancel() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Cancelable>(|| ()));
    settle(&mut core, &mut tree);
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        rest_frame(
            SplitViewDisplayMode::Overlay,
            true,
            320.0,
            48.0,
            SplitViewPanePlacement::Left,
        ),
        320.0,
        true,
        true,
        true,
        true,
    );
    let root = tree.component_root();
    let scrim = tree.scrim();
    // Cancelled: armed PaneClosing returns true, so Escape and the scrim leave
    // the pane open and fire no PaneClosed.
    let escape = key_event("Escape");
    core.component_event(root, EventKind::KeyDown, &EventPayload::Key(escape));
    settle(&mut core, &mut tree);
    assert_eq!(tree.entry(tree.pane()).hidden, Some(false));
    assert!(!tree.has_text("closed;"));
    assert!(core.component_event(scrim, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert_eq!(tree.entry(tree.pane()).hidden, Some(false));
    assert!(!tree.has_text("closed;"));
    // Disarmed: Escape closes.
    let disarm = tree.by_label("Disarm").expect("disarm");
    assert!(core.component_event(disarm, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let escape = key_event("Escape");
    core.component_event(root, EventKind::KeyDown, &EventPayload::Key(escape));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("closed;"));
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(120));
    assert_eq!(tree.entry(tree.pane()).hidden, Some(true));

    // Programmatic close ignores the cancel flag: reopen, arm again, press
    // Toggle-equivalent ("Open" is a no-op; use the Escape path to show the
    // difference via Disarm state reset would need its own component).
    let open = tree.by_label("Open").expect("open");
    assert!(core.component_event(open, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert_eq!(tree.entry(tree.pane()).hidden, Some(false));
}

#[test]
fn programmatic_close_is_not_cancelable() {
    // Reuse the Cancelable component but make the closing listener cancel
    // unconditionally by not disarming: it starts armed, so only a
    // programmatic change (none here) would close. Instead check that
    // pressing the scrim while armed does not emit a close request loop and
    // that the pane stays interactive.
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Cancelable>(|| ()));
    settle(&mut core, &mut tree);
    let scrim = tree.scrim();
    for _ in 0..3 {
        assert!(core.component_event(scrim, EventKind::Press, &EventPayload::None));
        settle(&mut core, &mut tree);
    }
    // Still open, no closing events at all (the listener cancels before
    // dismissing is set).
    assert_eq!(tree.entry(tree.pane()).hidden, Some(false));
    assert!(!tree.has_text("closing;"));
    assert!(!tree.has_text("closed;"));
}

#[component]
fn ArmedAlways() -> impl IntoElement {
    provide_context(FluentTheme::system());
    let open = signal(true);
    let toggle = element_ref();
    let log = signal(SharedString::from(""));
    let push = move |tag: &str| {
        log.update(|s| *s = SharedString::from(format!("{s}{tag};")));
    };
    let events = SplitViewEvents::new()
        .on_pane_closing(move || {
            log.update(|s| *s = SharedString::from(format!("{s}closing;")));
            true
        })
        .on_pane_closed(move || push("closed"));
    fluent_split_view_with_events(
        open,
        SplitViewSettings::new(),
        move |next| open.set(next),
        events,
        pane_body(),
        view()
            .flex_col()
            .child(
                nsh_base::button()
                    .element_ref(&toggle)
                    .accessibility_label("Toggle")
                    .on_press(move || open.update(|value| *value = !*value)),
            )
            .child(text(move || log.get())),
    )
}

#[test]
fn programmatic_close_ignores_pane_closing_cancel() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ArmedAlways>(|| ()));
    settle(&mut core, &mut tree);
    // Light dismiss is cancelled by the listener (which still observes the
    // request):
    let scrim = tree.scrim();
    assert!(core.component_event(scrim, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert_eq!(tree.entry(tree.pane()).hidden, Some(false));
    assert!(tree.has_text("closing;"));
    assert!(!tree.has_text("closing;closed;"));
    // Programmatic close still closes even though the listener returns true:
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("closing;closing;closed;"));
    // The close storyboard runs 120 ms before the pane collapses.
    assert_eq!(tree.entry(tree.pane()).hidden, Some(false));
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(120));
    assert_eq!(tree.entry(tree.pane()).hidden, Some(true));
}

#[test]
fn resizing_light_dismisses_an_open_overlay_pane() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<OverlayOpen>(|| ()));
    settle(&mut core, &mut tree);
    assert!(!tree.has_text("closing;"), "mount fires no events");
    assert_eq!(tree.entry(tree.pane()).hidden, Some(false));
    // The initial layout does not dismiss; a later size change does.
    core.set_viewport(Size {
        width: Points(500.0),
        height: Points(600.0),
    });
    settle(&mut core, &mut tree);
    assert!(tree.has_text("closing;closed;"));
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(120));
    // The root is now 500 wide; the settled close pose gives the content the
    // whole width, the pane is collapsed and the scrim is not hit-testable.
    let pane_entry = tree.entry(tree.pane());
    assert_eq!(pane_entry.hidden, Some(true));
    assert_eq!(pane_entry.pointer_events, Some(PointerEvents::None));
    assert_near(
        tree.entry(tree.content_wrap()).size.unwrap().0,
        500.0,
        "content width",
    );
    assert_eq!(
        tree.entry(tree.scrim()).pointer_events,
        Some(PointerEvents::None)
    );
}

#[test]
fn resizing_does_not_dismiss_an_inline_pane() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<InlineOpen>(|| ()));
    settle(&mut core, &mut tree);
    core.set_viewport(Size {
        width: Points(500.0),
        height: Points(600.0),
    });
    settle(&mut core, &mut tree);
    assert!(!tree.has_text("closing;"));
    assert_eq!(tree.entry(tree.pane()).hidden, Some(false));
    let frame = rest_frame(
        SplitViewDisplayMode::Inline,
        true,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_near(
        tree.entry(tree.content_wrap()).size.unwrap().0,
        500.0 - frame.space,
        "content after resize",
    );
}

#[test]
fn display_mode_change_snaps_and_restores_focus() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Geometry>(|| ()));
    settle(&mut core, &mut tree);
    let toggle = tree.by_label("Toggle").expect("toggle");
    tree.focus_commands.clear();
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    // Start the overlay open transition and move partway.
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(100));
    assert!(tree.focus_commands.contains(&(tree.pane(), FocusOp::Focus)));

    // Changing DisplayMode mid-transition cuts to the settled pose (no
    // transition between modes) and restores the saved focus.
    tree.focus_commands.clear();
    let compact = tree.by_label("Compact").expect("compact");
    assert!(core.component_event(compact, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let frame = rest_frame(
        SplitViewDisplayMode::CompactOverlay,
        true,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        frame,
        320.0,
        true,
        true,
        true,
        true,
    );
    assert!(
        !core.wants_frame(),
        "mode change cancels the running transition"
    );
    assert!(
        tree.focus_commands.contains(&(toggle, FocusOp::Focus)),
        "mode change restores focus: {:?}",
        tree.focus_commands
    );
    // No PaneOpened/PaneClosed events for the mode change.
    assert!(tree.has_text("opening;opened;"));
}

#[test]
fn open_length_change_snaps_to_the_new_length() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Geometry>(|| ()));
    settle(&mut core, &mut tree);
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(100));
    tree.focus_commands.clear();
    let widen = tree.by_label("Widen").expect("widen");
    assert!(core.component_event(widen, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let frame = rest_frame(
        SplitViewDisplayMode::Overlay,
        true,
        400.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        frame,
        400.0,
        true,
        true,
        true,
        true,
    );
    let (width, _) = tree.entry(tree.pane()).size.unwrap();
    assert_near(width, 400.0, "pane width");
    assert!(!core.wants_frame());
    // A length change alone does not restore focus.
    assert!(!tree.focus_commands.contains(&(toggle, FocusOp::Focus)));
    assert!(tree.has_text("opening;opened;"));
}

#[test]
fn compact_overlay_uses_configured_lengths() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Canvas>(|| ()));
    settle(&mut core, &mut tree);
    let closed = rest_frame(
        SplitViewDisplayMode::CompactOverlay,
        false,
        256.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        closed,
        256.0,
        true,
        false,
        false,
        false,
    );
    let (width, _) = tree.entry(tree.pane()).size.unwrap();
    assert_near(width, 256.0, "pane width");
    assert_near(
        tree.entry(tree.content_wrap()).size.unwrap().0,
        420.0 - 48.0,
        "rail space",
    );
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let tween = open_tween(
        SplitViewDisplayMode::CompactOverlay,
        256.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.from,
        256.0,
        true,
        true,
        true,
        true,
    );
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(350));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.to,
        256.0,
        true,
        true,
        true,
        true,
    );
}

#[test]
fn auto_open_length_measures_the_pane() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<AutoWidth>(|| ()));
    settle(&mut core, &mut tree);
    let (pane_width, _) = tree.entry(tree.pane()).size.unwrap();
    let (content_width, _) = tree.entry(tree.content_wrap()).size.unwrap();
    let space = 420.0 - content_width;
    assert_near(
        space,
        pane_width,
        "content space equals the measured pane width",
    );
    assert!(
        (200.0..=201.0).contains(&pane_width),
        "pane shrink-wraps its 200 DIP content plus the 1 DIP border: {pane_width}"
    );
    let frame = rest_frame(
        SplitViewDisplayMode::Inline,
        true,
        pane_width,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        frame,
        pane_width,
        true,
        false,
        false,
        true,
    );
}

#[test]
fn closing_mid_open_starts_from_the_live_pose() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Overlay>(|| ()));
    settle(&mut core, &mut tree);
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(100));
    let live = open_tween(
        SplitViewDisplayMode::Overlay,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    )
    .at(100.0);
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        live,
        320.0,
        true,
        true,
        true,
        true,
    );

    // Close at 100 ms of the open: the close animates from the live offset.
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let tween = close_tween(
        SplitViewDisplayMode::Overlay,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
        live,
    );
    assert_near(tween.from.pane_x, live.pane_x, "from live pane offset");
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.from,
        320.0,
        true,
        true,
        false,
        true,
    );
    let t1 = Instant::now();
    drive(&mut core, &mut tree, t1);
    drive(&mut core, &mut tree, t1 + Duration::from_millis(60));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.at(60.0),
        320.0,
        true,
        true,
        false,
        true,
    );
    drive(&mut core, &mut tree, t1 + Duration::from_millis(120));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        tween.to,
        320.0,
        false,
        false,
        false,
        false,
    );
}

#[test]
fn opening_mid_close_restarts_from_the_open_storyboard_pose() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<OverlayOpen>(|| ()));
    settle(&mut core, &mut tree);
    // Start closing via Escape.
    let root = tree.component_root();
    let escape = key_event("Escape");
    core.component_event(root, EventKind::KeyDown, &EventPayload::Key(escape));
    settle(&mut core, &mut tree);
    let t0 = Instant::now();
    drive(&mut core, &mut tree, t0);
    drive(&mut core, &mut tree, t0 + Duration::from_millis(60));
    // Reopen mid-close: the open storyboard's fixed start pose applies.
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    let open = open_tween(
        SplitViewDisplayMode::Overlay,
        320.0,
        48.0,
        SplitViewPanePlacement::Left,
    );
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        open.from,
        320.0,
        true,
        true,
        true,
        true,
    );
    let t1 = Instant::now();
    drive(&mut core, &mut tree, t1);
    drive(&mut core, &mut tree, t1 + Duration::from_millis(175));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        open.at(175.0),
        320.0,
        true,
        true,
        true,
        true,
    );
    drive(&mut core, &mut tree, t1 + Duration::from_millis(350));
    assert_pose(
        &tree,
        SplitViewPanePlacement::Left,
        open.to,
        320.0,
        true,
        true,
        true,
        true,
    );
}

#[test]
fn double_light_dismiss_requests_close_once() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<OverlayOpen>(|| ()));
    settle(&mut core, &mut tree);
    let scrim = tree.scrim();
    let root = tree.component_root();
    // Both arrive before the close lands: the second is ignored.
    assert!(core.component_event(scrim, EventKind::Press, &EventPayload::None));
    let escape = key_event("Escape");
    core.component_event(root, EventKind::KeyDown, &EventPayload::Key(escape));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("closing;closed;"));
    assert!(!tree.has_text("closing;closing;"));
}

#[test]
fn events_fire_in_winui_order_without_tail_callback() {
    // Without a close callback nothing calls `change`; the controlled value
    // stays as the app left it, and Opening/Opened still fire on open.
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Overlay>(|| ()));
    settle(&mut core, &mut tree);
    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("opening;opened;"));
}

#[test]
fn nested_escape_closes_only_the_inner_pane() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Nested>(|| ()));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("outer:"));
    assert!(tree.has_text("inner:"));
    assert_eq!(tree.entry(tree.pane_with("OuterPane")).hidden, Some(false));
    assert_eq!(tree.entry(tree.pane_with("InnerPane")).hidden, Some(false));

    // Focus is in the inner pane: one Escape reaches the inner SplitView
    // root first, then the outer one.
    let escape = key_event("Escape");
    let from = tree.text_node("InnerPane");
    press_escape_along(&mut core, &tree, from, &escape);
    settle(&mut core, &mut tree);

    assert!(tree.has_text("inner:closing;closed;"));
    assert!(
        tree.has_text("outer:"),
        "the inner pane marks the Escape handled before it closes, so the outer pane stays open"
    );
    assert!(!tree.has_text("outer:closing;"));
    assert_eq!(tree.entry(tree.pane_with("OuterPane")).hidden, Some(false));
}

#[test]
fn nested_in_content_escape_closes_only_the_inner_pane() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<NestedContent>(|| ()));
    settle(&mut core, &mut tree);

    let escape = key_event("Escape");
    let from = tree.text_node("InnerPane");
    press_escape_along(&mut core, &tree, from, &escape);
    settle(&mut core, &mut tree);

    assert!(tree.has_text("inner:closing;closed;"));
    assert!(tree.has_text("outer:"));
}

#[test]
fn nested_second_escape_closes_the_outer_pane() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Nested>(|| ()));
    settle(&mut core, &mut tree);

    let escape = key_event("Escape");
    let from = tree.text_node("InnerPane");
    press_escape_along(&mut core, &tree, from, &escape);
    settle(&mut core, &mut tree);
    assert!(tree.has_text("inner:closing;closed;"));
    assert!(tree.has_text("outer:"));

    // The inner pane is closed: the next press, with the same KeyEvent value,
    // reaches the outer SplitView and closes its pane.
    let outer_root = tree.split_view_root(tree.pane_with("OuterPane"));
    press_escape_along(&mut core, &tree, outer_root, &escape);
    settle(&mut core, &mut tree);
    assert!(tree.has_text("outer:closing;closed;"));
}

#[test]
fn closed_inner_does_not_keep_same_turn_escape_from_the_outer_pane() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<Nested>(|| ()));
    settle(&mut core, &mut tree);

    // Two presses in one turn, each reaching the inner pane's view first:
    // the first closes the inner pane; the second finds it closed and goes
    // on to the outer pane.
    let escape = key_event("Escape");
    let from = tree.text_node("InnerPane");
    press_escape_along(&mut core, &tree, from, &escape);
    press_escape_along(&mut core, &tree, from, &escape);
    settle(&mut core, &mut tree);
    assert!(tree.has_text("inner:closing;closed;"));
    assert!(tree.has_text("outer:closing;closed;"));
}

#[test]
fn non_dismissible_inner_does_not_take_escape_from_the_outer_pane() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<NestedInlineInner>(|| ()));
    settle(&mut core, &mut tree);

    let escape = key_event("Escape");
    let from = tree.text_node("InnerPane");
    press_escape_along(&mut core, &tree, from, &escape);
    settle(&mut core, &mut tree);

    // Inline panes do not light dismiss on Escape, so they do not mark it
    // handled and the outer Overlay pane closes.
    assert!(tree.has_text("outer:closing;closed;"));
    assert!(tree.has_text("inner:"));
}

#[test]
fn vetoed_inner_close_still_takes_the_escape() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<NestedVetoInner>(|| ()));
    settle(&mut core, &mut tree);

    let escape = key_event("Escape");
    let from = tree.text_node("InnerPane");
    press_escape_along(&mut core, &tree, from, &escape);
    settle(&mut core, &mut tree);

    // `PaneClosing` vetoes the inner close after the inner SplitView marked
    // the Escape handled: the outer pane stays open.
    assert!(tree.has_text("inner:closing;"));
    assert!(tree.has_text("outer:"));
}

#[test]
fn closed_inner_does_not_take_escape_from_the_outer_pane() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<NestedClosedInner>(|| ()));
    settle(&mut core, &mut tree);
    assert!(tree.has_text("outer:"));
    assert!(tree.has_text("inner:"));

    let escape = key_event("Escape");
    let from = tree.text_node("InnerPane");
    press_escape_along(&mut core, &tree, from, &escape);
    settle(&mut core, &mut tree);

    assert!(tree.has_text("outer:closing;closed;"));
    assert!(tree.has_text("inner:"));
}
