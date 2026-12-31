use super::*;
use nsh_core::{
    AccessibilityState, ApproxTextEngine, Color, Core, EventKind, EventPayload, MountItem,
    PayloadValue, Points, ROOT_ID, Size,
    element::{JsEvent, Root},
};
use std::collections::HashMap;

#[derive(Default)]
struct Tree {
    labels: HashMap<u32, Option<String>>,
    state: HashMap<u32, AccessibilityState>,
    texts: HashMap<u32, String>,
    styles: HashMap<u32, (Color, Color, f32, f32, f32)>,
    frames: HashMap<u32, (f32, f32)>,
    origins: HashMap<u32, (f32, f32)>,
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
                MountItem::ViewStyle { id, style } => {
                    self.styles.insert(
                        *id,
                        (
                            style.background_color,
                            style.borders.colors[0],
                            style.borders.widths.top.0,
                            style.border_radius.0,
                            style.outline.width.0,
                        ),
                    );
                }
                MountItem::Frame { id, frame } => {
                    self.frames
                        .insert(*id, (frame.size.width.0, frame.size.height.0));
                    self.origins
                        .insert(*id, (frame.origin.x.0, frame.origin.y.0));
                }
                MountItem::Delete { id } => {
                    self.labels.remove(id);
                    self.state.remove(id);
                    self.texts.remove(id);
                    self.styles.remove(id);
                    self.frames.remove(id);
                    self.origins.remove(id);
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

fn settle(core: &mut Core<ApproxTextEngine>, tree: &mut Tree, rounds: usize) {
    for _ in 0..rounds {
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

fn small_core() -> Core<ApproxTextEngine> {
    Core::new(
        ApproxTextEngine,
        Size {
            width: Points(300.),
            height: Points(300.),
        },
    )
}

fn reduced_theme() -> FluentTheme {
    FluentTheme::system().with_reduced_motion()
}

#[component]
fn ControlledTip() -> impl IntoElement {
    provide_context(reduced_theme());
    let open = signal(false);
    let opened = signal(0);
    let closed = signal(0);
    let action_clicks = signal(0);
    let close_clicks = signal(0);
    let last_reason = signal(SharedString::from("none"));
    let cancel_close = signal(false);
    let settings = TeachingTipSettings::new()
        .title("This is the title")
        .subtitle("And this is the subtitle")
        .icon("arrow_sync")
        .content(|| text("Main content").into_element())
        .action_button_content("Action")
        .close_button_content("Close");
    let events = TeachingTipEvents::new()
        .on_open_change(move |next| open.set(next))
        .on_opened(move || opened.update(|n| *n += 1))
        .on_action_button_click(move || action_clicks.update(|n| *n += 1))
        .on_close_button_click(move || close_clicks.update(|n| *n += 1))
        .on_closing(move |_| cancel_close.get())
        .on_closed(move |reason| {
            closed.update(|n| *n += 1);
            last_reason.set(SharedString::from(match reason {
                TeachingTipCloseReason::CloseButton => "close-button",
                TeachingTipCloseReason::LightDismiss => "light-dismiss",
                TeachingTipCloseReason::Programmatic => "programmatic",
            }));
        });
    view()
        .child(
            nsh_base::button()
                .accessibility_label("Toggle")
                .on_press(move || open.update(|value| *value = !*value))
                .child(text("Toggle")),
        )
        .child(text(move || {
            SharedString::from(format!(
                "opened={} closed={} action={} close={} reason={}",
                opened.get(),
                closed.get(),
                action_clicks.get(),
                close_clicks.get(),
                last_reason.get()
            ))
        }))
        .child(
            nsh_base::button()
                .accessibility_label("CancelNext")
                .on_press(move || cancel_close.set(true))
                .child(text("CancelNext")),
        )
        .child(
            nsh_base::button()
                .accessibility_label("AllowNext")
                .on_press(move || cancel_close.set(false))
                .child(text("AllowNext")),
        )
        .child(fluent_teaching_tip_with_open(
            settings,
            computed(move || Some(open.get())),
            false,
            events,
        ))
}

#[component]
fn LightDismissTip() -> impl IntoElement {
    provide_context(reduced_theme());
    let open = signal(true);
    let closed_reason = signal(SharedString::from("none"));
    let settings = TeachingTipSettings::new()
        .title("Transient")
        .subtitle("Tap outside")
        .action_button_content("Action")
        .is_light_dismiss_enabled(true);
    let events = TeachingTipEvents::new()
        .on_open_change(move |next| open.set(next))
        .on_closed(move |reason| {
            closed_reason.set(SharedString::from(match reason {
                TeachingTipCloseReason::CloseButton => "close-button",
                TeachingTipCloseReason::LightDismiss => "light-dismiss",
                TeachingTipCloseReason::Programmatic => "programmatic",
            }));
        });
    view()
        .child(text(move || {
            SharedString::from(format!(
                "open={} reason={}",
                open.get(),
                closed_reason.get()
            ))
        }))
        .child(fluent_teaching_tip_with_open(
            settings,
            computed(move || Some(open.get())),
            false,
            events,
        ))
}

#[component]
fn HeaderCloseTip() -> impl IntoElement {
    provide_context(reduced_theme());
    let open = signal(true);
    let closed_reason = signal(SharedString::from("none"));
    let settings = TeachingTipSettings::new()
        .title("Header close")
        .subtitle("No footer buttons");
    let events = TeachingTipEvents::new()
        .on_open_change(move |next| open.set(next))
        .on_closed(move |reason| {
            closed_reason.set(SharedString::from(match reason {
                TeachingTipCloseReason::CloseButton => "close-button",
                TeachingTipCloseReason::LightDismiss => "light-dismiss",
                TeachingTipCloseReason::Programmatic => "programmatic",
            }));
        });
    view()
        .child(text(move || {
            SharedString::from(format!(
                "open={} reason={}",
                open.get(),
                closed_reason.get()
            ))
        }))
        .child(fluent_teaching_tip_with_open(
            settings,
            computed(move || Some(open.get())),
            false,
            events,
        ))
}

#[component]
fn ContrastHeaderCloseTip() -> impl IntoElement {
    provide_context(FluentTheme::system().with_high_contrast_preview());
    let open = signal(true);
    let settings = TeachingTipSettings::new().title("Header close");
    let events = TeachingTipEvents::new().on_open_change(move |next| open.set(next));
    fluent_teaching_tip_with_open(settings, computed(move || Some(open.get())), false, events)
}

#[component]
fn DoesNotFitTip() -> impl IntoElement {
    provide_context(reduced_theme());
    let open = signal(true);
    let events_log = signal(SharedString::from(""));
    let settings = TeachingTipSettings::new().title("Too big");
    let events = TeachingTipEvents::new()
        .on_open_change(move |next| {
            open.set(next);
            events_log.update(|log| {
                *log = SharedString::from(format!("{}open({next});", log));
            });
        })
        .on_closing(move |reason| {
            events_log.update(|log| {
                *log = SharedString::from(format!("{}closing({});", log, reason_name(reason)));
            });
            true // ignored: WinUI raises Closing without a deferral
        })
        .on_closed(move |reason| {
            events_log.update(|log| {
                *log = SharedString::from(format!("{}closed({});", log, reason_name(reason)));
            });
        });
    view()
        .child(text(move || events_log.get()))
        .child(fluent_teaching_tip_with_open(
            settings,
            computed(move || Some(open.get())),
            false,
            events,
        ))
}

#[component]
fn TargetedTip() -> impl IntoElement {
    provide_context(reduced_theme());
    let target = element_ref();
    let opened = signal(0);
    let settings = TeachingTipSettings::new()
        .title("Targeted")
        .subtitle("With a tail")
        .target(&target);
    let events = TeachingTipEvents::new().on_opened(move || opened.update(|n| *n += 1));
    view()
        .child(
            view()
                .absolute()
                .left(px(40.0))
                .top(px(200.0))
                .w(px(100.0))
                .h(px(40.0))
                .element_ref(&target),
        )
        .child(text(move || {
            SharedString::from(format!("opened={}", opened.get()))
        }))
        .child(fluent_teaching_tip_with_open(
            settings,
            Some(true),
            true,
            events,
        ))
}

#[component]
fn MovableTargetTip() -> impl IntoElement {
    provide_context(reduced_theme());
    let target = element_ref();
    let target_x = signal(40.0_f32);
    let open = signal(true);
    let settings = TeachingTipSettings::new()
        .title("Movable")
        .preferred_placement(TeachingTipPlacementMode::Right)
        .target(&target);
    let events = TeachingTipEvents::new().on_open_change(move |next| open.set(next));
    view()
        .child(
            view()
                .absolute()
                .left(move || px(target_x.get()))
                .top(px(200.0))
                .w(px(80.0))
                .h(px(40.0))
                .element_ref(&target),
        )
        .child(
            nsh_base::button()
                .accessibility_label("MoveTarget")
                .on_press(move || target_x.set(650.0))
                .child(text("MoveTarget")),
        )
        .child(
            nsh_base::button()
                .accessibility_label("ResetTarget")
                .on_press(move || target_x.set(40.0))
                .child(text("ResetTarget")),
        )
        .child(fluent_teaching_tip_with_open(
            settings,
            computed(move || Some(open.get())),
            false,
            events,
        ))
}

fn reason_name(reason: TeachingTipCloseReason) -> &'static str {
    match reason {
        TeachingTipCloseReason::CloseButton => "close-button",
        TeachingTipCloseReason::LightDismiss => "light-dismiss",
        TeachingTipCloseReason::Programmatic => "programmatic",
    }
}

// --- Pure geometry and placement -------------------------------------------------

fn input(
    width: f32,
    height: f32,
    target: Option<TipRect>,
    window_width: f32,
    window_height: f32,
) -> PlacementInput {
    PlacementInput {
        content_width: width,
        content_height: height,
        target,
        window_width,
        window_height,
        preferred: TeachingTipPlacementMode::Auto,
        constrain: true,
        rtl: false,
        cached: TeachingTipPlacementMode::Auto,
        hero_present: false,
        hero_setting: TeachingTipHeroContentPlacementMode::Auto,
        hero_height: 0.0,
        non_hero_height: 0.0,
    }
}

#[test]
fn defaults_follow_winui() {
    let runtime = nsh_core::element::Runtime::default();
    let _entered = runtime.enter();
    let settings = TeachingTipSettings::default();
    assert_eq!(settings.title.get(), None);
    assert_eq!(settings.subtitle.get(), None);
    assert_eq!(settings.icon.get(), None);
    assert!(settings.content.is_none());
    assert!(settings.hero_content.is_none());
    assert_eq!(settings.action_button_content.get(), None);
    assert_eq!(settings.close_button_content.get(), None);
    assert_eq!(
        settings.preferred_placement.get(),
        TeachingTipPlacementMode::Auto
    );
    assert_eq!(
        settings.hero_content_placement.get(),
        TeachingTipHeroContentPlacementMode::Auto
    );
    assert_eq!(
        settings.tail_visibility.get(),
        TeachingTipTailVisibility::Auto
    );
    assert_eq!(settings.placement_margin.get(), EdgeInsets::all(px(0.0)));
    assert!(settings.should_constrain_to_root_bounds.get());
    assert!(!settings.is_light_dismiss_enabled.get());
    assert!(settings.target.is_none());
    assert_eq!(
        TeachingTipCloseReason::default(),
        TeachingTipCloseReason::Programmatic
    );
}

#[test]
fn animation_constants_match_winui() {
    assert_eq!(EXPAND_MS, 300.0);
    assert_eq!(CONTRACT_MS, 200.0);
    assert_eq!(EXPAND_EASING, Easing::Bezier(0.1, 0.9, 0.2, 1.0));
    assert_eq!(CONTRACT_EASING, Easing::Bezier(0.7, 0.0, 1.0, 0.5));
    assert_eq!(expand_start_scale(320.0, 40.0), (0.01, 0.01));
    assert_eq!(expand_start_scale(2000.0, 40.0), (0.01, 0.01));
    assert_eq!(expand_start_scale(0.0, 0.0), (0.01, 0.01));
    assert_eq!(contract_end_scale(336.0, 40.0), (20.0 / 336.0, 0.5));
    assert_eq!(contract_end_scale(0.0, 0.0), (20.0 / 320.0, 20.0 / 320.0));
    // Expand start scale is capped at 0.01 (so very large tips start even
    // smaller), while contract end is not capped.
    let huge = 4000.0;
    assert_eq!(expand_start_scale(huge, 40.0), (20.0 / huge, 0.01));
    assert_eq!(contract_end_scale(huge, 40.0), (20.0 / huge, 0.5));
}

#[test]
fn pivot_table_matches_winui() {
    let w = 336.0;
    let h = 120.0;
    use TeachingTipPlacementMode::*;
    let cases = [
        (Auto, (w / 2.0, h / 2.0)),
        (Top, (w / 2.0, h - 8.0)),
        (Bottom, (w / 2.0, 8.0)),
        (Left, (w - 8.0, h / 2.0)),
        (Right, (8.0, h / 2.0)),
        (TopRight, (19.0, h - 8.0)),
        (TopLeft, (w - 19.0, h - 8.0)),
        (BottomRight, (19.0, 8.0)),
        (BottomLeft, (w - 19.0, 8.0)),
        (LeftTop, (w - 8.0, h - 19.0)),
        (LeftBottom, (w - 8.0, 19.0)),
        (RightTop, (8.0, h - 19.0)),
        (RightBottom, (8.0, 19.0)),
        (Center, (w / 2.0, h - 8.0)),
    ];
    for (mode, expected) in cases {
        assert_eq!(pivot_for(mode, w, h), expected, "{mode:?}");
    }
}

#[test]
fn tail_boxes_match_winui_grid() {
    let size = Size {
        width: Points(336.0),
        height: Points(120.0),
    };
    use TeachingTipPlacementMode::*;
    let cases = [
        (Auto, None),
        (
            Top,
            Some(TailBox {
                x: 158.0,
                y: 110.0,
                width: 20.0,
                height: 10.0,
            }),
        ),
        (
            TopRight,
            Some(TailBox {
                x: 18.0,
                y: 110.0,
                width: 20.0,
                height: 10.0,
            }),
        ),
        (
            TopLeft,
            Some(TailBox {
                x: 298.0,
                y: 110.0,
                width: 20.0,
                height: 10.0,
            }),
        ),
        (
            Bottom,
            Some(TailBox {
                x: 158.0,
                y: 0.0,
                width: 20.0,
                height: 10.0,
            }),
        ),
        (
            BottomRight,
            Some(TailBox {
                x: 18.0,
                y: 0.0,
                width: 20.0,
                height: 10.0,
            }),
        ),
        (
            BottomLeft,
            Some(TailBox {
                x: 298.0,
                y: 0.0,
                width: 20.0,
                height: 10.0,
            }),
        ),
        (
            Left,
            Some(TailBox {
                x: 326.0,
                y: 50.0,
                width: 10.0,
                height: 20.0,
            }),
        ),
        (
            LeftTop,
            Some(TailBox {
                x: 326.0,
                y: 82.0,
                width: 10.0,
                height: 20.0,
            }),
        ),
        (
            LeftBottom,
            Some(TailBox {
                x: 326.0,
                y: 18.0,
                width: 10.0,
                height: 20.0,
            }),
        ),
        (
            Right,
            Some(TailBox {
                x: 0.0,
                y: 50.0,
                width: 10.0,
                height: 20.0,
            }),
        ),
        (
            RightTop,
            Some(TailBox {
                x: 0.0,
                y: 82.0,
                width: 10.0,
                height: 20.0,
            }),
        ),
        (
            RightBottom,
            Some(TailBox {
                x: 0.0,
                y: 18.0,
                width: 10.0,
                height: 20.0,
            }),
        ),
        (
            Center,
            Some(TailBox {
                x: 158.0,
                y: 110.0,
                width: 20.0,
                height: 10.0,
            }),
        ),
    ];
    for (mode, expected) in cases {
        assert_eq!(tail_box(mode, size), expected, "{mode:?}");
    }
}

#[test]
fn tail_markup_draws_fill_and_open_border() {
    let fill = Hsla {
        h: 0.0,
        s: 0.0,
        l: 0.98,
        a: 1.0,
    };
    let stroke = Hsla {
        h: 0.0,
        s: 0.0,
        l: 0.0,
        a: 0.15,
    };
    let top = tail_markup(TeachingTipPlacementMode::Top, fill, stroke);
    assert!(top.contains("points=\"0,0 10,10 20,0\""));
    assert!(top.contains("M2.083 2 L10 9.5 L17.917 2"));
    assert!(top.contains("fill=\"none\""));
    let left = tail_markup(TeachingTipPlacementMode::LeftTop, fill, stroke);
    assert!(left.contains("viewBox=\"0 0 10 20\""));
    assert!(left.contains("points=\"0,0 10,10 0,20\""));
    assert!(left.contains("M2 2.083 L9.5 10 L2 17.917"));
    let right = tail_markup(TeachingTipPlacementMode::RightBottom, fill, stroke);
    assert!(right.contains("points=\"10,0 0,10 10,20\""));
    assert!(right.contains("M8 2.083 L0.5 10 L8 17.917"));
    assert_eq!(
        tail_markup(TeachingTipPlacementMode::Auto, fill, stroke),
        ""
    );
}

#[test]
fn tail_visibility_and_hero_placement_follow_winui() {
    use TeachingTipPlacementMode as Placement;
    use TeachingTipTailVisibility as Tail;
    assert_eq!(
        effective_tail_placement(Placement::Top, true, Tail::Auto),
        Placement::Top
    );
    assert_eq!(
        effective_tail_placement(Placement::Top, false, Tail::Auto),
        Placement::Auto
    );
    assert_eq!(
        effective_tail_placement(Placement::Top, false, Tail::Visible),
        Placement::Top
    );
    assert_eq!(
        effective_tail_placement(Placement::Top, true, Tail::Collapsed),
        Placement::Auto
    );
    assert_eq!(
        effective_tail_placement(Placement::Top, false, Tail::Collapsed),
        Placement::Auto
    );

    use TeachingTipHeroContentPlacementMode as Hero;
    for bottom in [
        Placement::Bottom,
        Placement::BottomLeft,
        Placement::BottomRight,
        Placement::LeftBottom,
        Placement::RightBottom,
    ] {
        assert_eq!(effective_hero_placement(bottom, Hero::Auto), Hero::Bottom);
    }
    for top in [
        Placement::Auto,
        Placement::Top,
        Placement::TopLeft,
        Placement::TopRight,
        Placement::Left,
        Placement::LeftTop,
        Placement::Right,
        Placement::RightTop,
        Placement::Center,
    ] {
        assert_eq!(effective_hero_placement(top, Hero::Auto), Hero::Top);
    }
    assert_eq!(
        effective_hero_placement(Placement::Bottom, Hero::Top),
        Hero::Top
    );
    assert_eq!(
        effective_hero_placement(Placement::Top, Hero::Bottom),
        Hero::Bottom
    );
}

#[test]
fn untargeted_positioning_uses_window_margins() {
    let no_margin = Margins::default();
    use TeachingTipPlacementMode::*;
    let (w, h) = (600.0, 400.0);
    let (tw, th) = (336.0, 100.0);
    // Auto and Bottom sit 24 DIP from the bottom edge, horizontally centered.
    assert_eq!(
        position_untargeted(Auto, w, h, tw, th, no_margin),
        (132.0, 276.0)
    );
    assert_eq!(
        position_untargeted(Bottom, w, h, tw, th, no_margin),
        (132.0, 276.0)
    );
    assert_eq!(
        position_untargeted(Top, w, h, tw, th, no_margin),
        (132.0, 24.0)
    );
    assert_eq!(
        position_untargeted(Left, w, h, tw, th, no_margin),
        (24.0, 150.0)
    );
    assert_eq!(
        position_untargeted(Right, w, h, tw, th, no_margin),
        (240.0, 150.0)
    );
    assert_eq!(
        position_untargeted(TopLeft, w, h, tw, th, no_margin),
        (24.0, 24.0)
    );
    assert_eq!(
        position_untargeted(TopRight, w, h, tw, th, no_margin),
        (240.0, 24.0)
    );
    assert_eq!(
        position_untargeted(BottomLeft, w, h, tw, th, no_margin),
        (24.0, 276.0)
    );
    assert_eq!(
        position_untargeted(BottomRight, w, h, tw, th, no_margin),
        (240.0, 276.0)
    );
    assert_eq!(
        position_untargeted(Center, w, h, tw, th, no_margin),
        (132.0, 150.0)
    );

    let margin = Margins {
        left: 10.0,
        top: 20.0,
        right: 30.0,
        bottom: 40.0,
    };
    // Near offsets add, far offsets subtract, and centering shifts by the
    // difference of near and far margins.
    assert_eq!(
        position_untargeted(Bottom, w, h, tw, th, margin),
        (
            (0.0 + w) / 2.0 - tw / 2.0 + 10.0 - 30.0,
            h - (th + 24.0 + 40.0)
        )
    );
    assert_eq!(
        position_untargeted(Top, w, h, tw, th, margin),
        (112.0, 44.0)
    );
    assert_eq!(
        position_untargeted(Left, w, h, tw, th, margin),
        (34.0, 130.0)
    );
    assert_eq!(
        position_untargeted(Right, w, h, tw, th, margin),
        (210.0, 130.0)
    );
}

#[test]
fn effective_placement_rules_follow_winui() {
    use TeachingTipPlacementMode::*;
    // Untargeted: fits when the window is strictly larger than the tip.
    let fits = input(336.0, 100.0, None, 600.0, 400.0);
    assert_eq!(determine_effective_placement(&fits), (Bottom, false));
    let exact = input(600.0, 400.0, None, 600.0, 400.0);
    assert_eq!(determine_effective_placement(&exact), (Top, true));
    let too_small = input(336.0, 100.0, None, 300.0, 400.0);
    assert_eq!(determine_effective_placement(&too_small), (Top, true));
    // A cached placement does not bypass the untargeted fit check.
    let mut cached_too_small = input(336.0, 100.0, None, 300.0, 400.0);
    cached_too_small.cached = Bottom;
    assert_eq!(
        determine_effective_placement(&cached_too_small),
        (Top, true)
    );
    // Unconstrained untargeted: preferred placement, Auto -> Top.
    let mut unconstrained = input(336.0, 100.0, None, 300.0, 400.0);
    unconstrained.constrain = false;
    assert_eq!(determine_effective_placement(&unconstrained), (Top, false));
    unconstrained.preferred = Left;
    assert_eq!(determine_effective_placement(&unconstrained), (Left, false));
    unconstrained.rtl = true;
    assert_eq!(
        determine_effective_placement(&unconstrained),
        (Right, false)
    );

    // Targeted: a target centered in a large window picks Top for Auto.
    let target = TipRect::new(250.0, 250.0, 100.0, 40.0);
    let mut targeted = input(336.0, 100.0, Some(target), 600.0, 600.0);
    assert_eq!(determine_effective_placement(&targeted), (Top, false));
    // Near the top edge there is no room above: Bottom wins.
    targeted.target = Some(TipRect::new(250.0, 30.0, 100.0, 40.0));
    assert_eq!(determine_effective_placement(&targeted), (Bottom, false));
    // Near the top-left corner the tip is wider than the target centre
    // offset, so Top/Bottom/Center are ruled out and Right wins.
    targeted.target = Some(TipRect::new(10.0, 30.0, 60.0, 40.0));
    let (placement, does_not_fit) = determine_effective_placement(&targeted);
    assert!(!does_not_fit);
    assert_eq!(placement, Right);
    // Cached placement wins while open as long as it still fits.
    targeted.cached = Right;
    assert_eq!(determine_effective_placement(&targeted), (Right, false));
    // Moving the target to the right edge invalidates the cached Right
    // placement, so the fallback order picks Left instead.
    targeted.preferred = Right;
    targeted.target = Some(TipRect::new(500.0, 250.0, 80.0, 40.0));
    assert_eq!(determine_effective_placement(&targeted), (Left, false));
    // If no direction fits, a cached placement does not keep the tip open.
    targeted.cached = Top;
    targeted.target = Some(TipRect::new(290.0, 290.0, 20.0, 20.0));
    targeted.content_width = 400.0;
    targeted.content_height = 400.0;
    let (_, does_not_fit) = determine_effective_placement(&targeted);
    assert!(does_not_fit);
    // RTL swaps horizontal preferences.
    let mut rtl = input(
        336.0,
        100.0,
        Some(TipRect::new(450.0, 450.0, 100.0, 40.0)),
        1000.0,
        1000.0,
    );
    rtl.preferred = LeftTop;
    assert_eq!(determine_effective_placement(&rtl), (LeftTop, false));
    rtl.rtl = true;
    assert_eq!(determine_effective_placement(&rtl), (RightTop, false));

    // Hero placement rules: a tall hero rules out left/right, and explicit
    // hero placement removes the opposite family.
    let mut hero = input(
        336.0,
        200.0,
        Some(TipRect::new(250.0, 300.0, 100.0, 40.0)),
        600.0,
        600.0,
    );
    hero.hero_present = true;
    hero.hero_height = 150.0;
    hero.non_hero_height = 80.0; // 150 > 80 - 20
    assert!(!determine_effective_placement(&hero).0.in_side_family());
    hero.hero_setting = TeachingTipHeroContentPlacementMode::Bottom;
    let (placement, does_not_fit) = determine_effective_placement(&hero);
    assert!(!does_not_fit);
    assert!(matches!(placement, Bottom | BottomLeft | BottomRight));
    hero.hero_setting = TeachingTipHeroContentPlacementMode::Top;
    hero.preferred = Top;
    let (placement, _) = determine_effective_placement(&hero);
    assert!(matches!(placement, Top | TopLeft | TopRight));

    // A target clipped by the window edge disables edge placements.
    let mut clipped = input(
        336.0,
        100.0,
        Some(TipRect::new(-10.0, 250.0, 100.0, 40.0)),
        600.0,
        600.0,
    );
    clipped.preferred = Left;
    let (placement, does_not_fit) = determine_effective_placement(&clipped);
    assert!(!does_not_fit);
    assert!(!matches!(placement, Left | LeftTop | LeftBottom));

    // No available placement anywhere means it does not fit.
    let mut cramped = input(
        400.0,
        400.0,
        Some(TipRect::new(290.0, 290.0, 20.0, 20.0)),
        600.0,
        600.0,
    );
    cramped.preferred = Center;
    let (_, does_not_fit) = determine_effective_placement(&cramped);
    assert!(does_not_fit);
}

trait PlacementFamily {
    fn in_side_family(self) -> bool;
}
impl PlacementFamily for TeachingTipPlacementMode {
    fn in_side_family(self) -> bool {
        matches!(
            self,
            TeachingTipPlacementMode::Left
                | TeachingTipPlacementMode::Right
                | TeachingTipPlacementMode::LeftTop
                | TeachingTipPlacementMode::LeftBottom
                | TeachingTipPlacementMode::RightTop
                | TeachingTipPlacementMode::RightBottom
        )
    }
}

#[test]
fn fallback_orders_follow_winui() {
    use TeachingTipPlacementMode::*;
    let base = placement_fallback_order(Auto);
    assert_eq!(
        base,
        [
            Top,
            Bottom,
            Left,
            Right,
            TopLeft,
            TopRight,
            BottomLeft,
            BottomRight,
            LeftTop,
            LeftBottom,
            RightTop,
            RightBottom,
            Center
        ]
    );
    assert_eq!(
        placement_fallback_order(Bottom),
        [
            Bottom,
            Top,
            Left,
            Right,
            BottomLeft,
            BottomRight,
            TopLeft,
            TopRight,
            LeftTop,
            LeftBottom,
            RightTop,
            RightBottom,
            Center
        ]
    );
    let left = placement_fallback_order(Left);
    assert_eq!(
        left,
        [
            Left,
            Right,
            Top,
            Bottom,
            LeftTop,
            LeftBottom,
            RightTop,
            RightBottom,
            TopLeft,
            TopRight,
            BottomLeft,
            BottomRight,
            Center
        ]
    );
    assert_eq!(
        placement_fallback_order(LeftTop),
        [
            LeftTop,
            LeftBottom,
            RightTop,
            RightBottom,
            TopLeft,
            TopRight,
            BottomLeft,
            BottomRight,
            Center,
            Left,
            Right,
            Top,
            Bottom
        ]
    );
    let right = placement_fallback_order(Right);
    assert_eq!(
        right,
        [
            Right,
            Left,
            Top,
            Bottom,
            RightTop,
            RightBottom,
            LeftTop,
            LeftBottom,
            TopLeft,
            TopRight,
            BottomLeft,
            BottomRight,
            Center
        ]
    );
    // Preferred placement is rotated to the front.
    assert_eq!(placement_fallback_order(TopRight)[0], TopRight);
    assert_eq!(placement_fallback_order(Center)[0], Center);
}

#[test]
fn targeted_positioning_matches_winui() {
    use TeachingTipPlacementMode::*;
    let target = TipRect::new(200.0, 200.0, 100.0, 40.0);
    let (tw, th) = (336.0, 100.0);
    let no_margin = Margins::default();
    let center_x = (2.0 * 200.0 + 100.0 - tw) / 2.0; // 82
    let center_y = (2.0 * 200.0 + 40.0 - th) / 2.0; // 170
    let target_center_x = (2.0 * 200.0 + 100.0) / 2.0; // 250
    let target_center_y = (2.0 * 200.0 + 40.0) / 2.0; // 220
    assert_eq!(
        position_targeted(Top, target, tw, th, no_margin),
        (center_x, 100.0)
    );
    assert_eq!(
        position_targeted(Bottom, target, tw, th, no_margin),
        (center_x, 240.0)
    );
    assert_eq!(
        position_targeted(Left, target, tw, th, no_margin),
        (-136.0, center_y)
    );
    assert_eq!(
        position_targeted(Right, target, tw, th, no_margin),
        (300.0, center_y)
    );
    assert_eq!(
        position_targeted(TopRight, target, tw, th, no_margin),
        (target_center_x - 28.0, 100.0)
    );
    assert_eq!(
        position_targeted(TopLeft, target, tw, th, no_margin),
        (target_center_x - tw + 28.0, 100.0)
    );
    assert_eq!(
        position_targeted(BottomRight, target, tw, th, no_margin),
        (target_center_x - 28.0, 240.0)
    );
    assert_eq!(
        position_targeted(BottomLeft, target, tw, th, no_margin),
        (target_center_x - tw + 28.0, 240.0)
    );
    assert_eq!(
        position_targeted(LeftTop, target, tw, th, no_margin),
        (-136.0, target_center_y - th + 28.0)
    );
    assert_eq!(
        position_targeted(LeftBottom, target, tw, th, no_margin),
        (-136.0, target_center_y - 28.0)
    );
    assert_eq!(
        position_targeted(RightTop, target, tw, th, no_margin),
        (300.0, target_center_y - th + 28.0)
    );
    assert_eq!(
        position_targeted(RightBottom, target, tw, th, no_margin),
        (300.0, target_center_y - 28.0)
    );
    // Center pins the tail tip to the target's vertical center minus margin.
    assert_eq!(
        position_targeted(Center, target, tw, th, no_margin),
        (center_x, 200.0 + 20.0 - th)
    );
    let margin = Margins {
        left: 5.0,
        top: 7.0,
        right: 11.0,
        bottom: 13.0,
    };
    assert_eq!(
        position_targeted(Top, target, tw, th, margin),
        (center_x, 100.0 - 7.0)
    );
    assert_eq!(
        position_targeted(Bottom, target, tw, th, margin),
        (center_x, 240.0 + 13.0)
    );
    assert_eq!(
        position_targeted(Left, target, tw, th, margin),
        (-136.0 - 5.0, center_y)
    );
    assert_eq!(
        position_targeted(Right, target, tw, th, margin),
        (300.0 + 11.0, center_y)
    );
    assert_eq!(
        position_targeted(Center, target, tw, th, margin),
        (center_x, 200.0 + 20.0 - th - 7.0)
    );
}

#[test]
fn flow_adjustment_swaps_horizontal_modes_only_in_rtl() {
    use TeachingTipPlacementMode::*;
    for mode in [
        Auto,
        Top,
        Bottom,
        Left,
        Right,
        TopLeft,
        TopRight,
        BottomLeft,
        BottomRight,
        LeftTop,
        LeftBottom,
        RightTop,
        RightBottom,
        Center,
    ] {
        assert_eq!(flow_adjusted(mode, false), mode);
    }
    let swapped = [
        (Left, Right),
        (Right, Left),
        (TopLeft, TopRight),
        (TopRight, TopLeft),
        (LeftTop, RightTop),
        (RightTop, LeftTop),
        (LeftBottom, RightBottom),
        (RightBottom, LeftBottom),
        (BottomLeft, BottomRight),
        (BottomRight, BottomLeft),
        (Auto, Auto),
        (Top, Top),
        (Bottom, Bottom),
        (Center, Center),
    ];
    for (original, expected) in swapped {
        assert_eq!(flow_adjusted(original, true), expected);
    }
}

// --- Headless component lifecycle ------------------------------------------------

#[test]
fn controlled_tip_opens_renders_and_closes_from_buttons() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ControlledTip>(|| ()));
    settle(&mut core, &mut tree, 3);
    assert!(!tree.has_text("This is the title"));

    let toggle = tree.by_label("Toggle").expect("toggle");
    assert!(core.component_event(toggle, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree, 4);
    assert!(tree.has_text("This is the title"));
    assert!(tree.has_text("And this is the subtitle"));
    assert!(tree.has_text("Main content"));
    assert!(tree.has_text("opened=1 closed=0 action=0 close=0 reason=none"));
    assert!(tree.by_label("Action").is_some());
    assert!(tree.by_label("Close").is_some());
    assert!(tree.by_label("Toggle").is_some());

    // The action button fires its click handler and leaves the tip open.
    let action = tree.by_label("Action").unwrap();
    assert!(core.component_event(action, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree, 3);
    assert!(tree.has_text("opened=1 closed=0 action=1 close=0 reason=none"));
    assert!(tree.has_text("This is the title"));

    // Canceling Closing keeps the tip open and does not fire Closed.
    let cancel = tree.by_label("CancelNext").unwrap();
    assert!(core.component_event(cancel, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree, 2);
    let close = tree.by_label("Close").unwrap();
    assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree, 3);
    assert!(tree.has_text("opened=1 closed=0 action=1 close=1 reason=none"));
    assert!(tree.has_text("This is the title"));

    // Allowing the close runs CloseButtonClick, then Closed(CloseButton).
    let allow = tree.by_label("AllowNext").unwrap();
    assert!(core.component_event(allow, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree, 2);
    let close = tree.by_label("Close").unwrap();
    assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree, 4);
    assert!(tree.has_text("opened=1 closed=1 action=1 close=2 reason=close-button"));
    assert!(!tree.has_text("This is the title"));
    assert!(!tree.has_text("Main content"));
}

#[test]
fn header_close_button_is_shown_without_footer_close() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<HeaderCloseTip>(|| ()));
    settle(&mut core, &mut tree, 4);
    assert!(tree.has_text("Header close"));
    assert!(tree.has_text("open=true reason=none"));
    let close = tree.by_label("Close").expect("header close button");
    assert!(core.component_event(close, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree, 4);
    assert!(tree.has_text("open=false reason=close-button"));
    assert!(!tree.has_text("Header close"));
}

fn inset_close_visual(tree: &Tree, close: u32) -> u32 {
    let candidates: Vec<u32> = tree
        .frames
        .iter()
        .filter_map(|(id, size)| {
            (*id != close
                && *size == (ALTERNATE_CLOSE_VISUAL, ALTERNATE_CLOSE_VISUAL)
                && tree
                    .styles
                    .get(id)
                    .is_some_and(|style| style.2 == 1.0 && style.3 == BUTTON_RADIUS))
            .then_some(*id)
        })
        .collect();
    assert_eq!(
        candidates.len(),
        1,
        "expected one 32 DIP inset close visual, got {candidates:?}"
    );
    candidates[0]
}

#[test]
fn header_close_is_an_inset_button_with_winui_states() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<HeaderCloseTip>(|| ()));
    settle(&mut core, &mut tree, 4);
    let close = tree.by_label("Close").expect("header close button");
    assert_eq!(
        tree.frames.get(&close),
        Some(&(ALTERNATE_CLOSE_SIZE, ALTERNATE_CLOSE_SIZE))
    );
    let visual = inset_close_visual(&tree, close);
    let outer = tree.styles.get(&close).copied().unwrap_or((
        Color::TRANSPARENT,
        Color::TRANSPARENT,
        0.0,
        0.0,
        0.0,
    ));
    assert_eq!(outer.0, Color::TRANSPARENT);
    assert_eq!(outer.2, 0.0);
    let rest = tree.styles[&visual];
    assert_eq!(rest.0, Color::TRANSPARENT);
    assert_eq!(rest.1, Color::TRANSPARENT);
    assert_eq!((rest.2, rest.3), (1.0, BUTTON_RADIUS));

    core.set_states(close, nsh_core::tailwind::state::HOVERED);
    settle(&mut core, &mut tree, 1);
    let outer_hover = tree.styles.get(&close).copied().unwrap_or((
        Color::TRANSPARENT,
        Color::TRANSPARENT,
        0.0,
        0.0,
        0.0,
    ));
    assert_eq!(outer_hover.0, Color::TRANSPARENT);
    assert_eq!(outer_hover.2, 0.0);
    let hover = tree.styles[&visual];
    assert_ne!(hover.0, Color::TRANSPARENT);
    assert_eq!(hover.1, hover.0);
    assert_eq!((hover.2, hover.3), (1.0, BUTTON_RADIUS));

    core.set_states(close, nsh_core::tailwind::state::PRESSED);
    settle(&mut core, &mut tree, 1);
    let pressed = tree.styles[&visual];
    assert_ne!(pressed.0, hover.0);
    assert_eq!(pressed.1, pressed.0);
    assert_eq!((pressed.2, pressed.3), (1.0, BUTTON_RADIUS));

    core.set_states(close, 0);
    settle(&mut core, &mut tree, 1);
    assert_eq!(tree.styles[&visual], rest);

    core.set_states(
        close,
        nsh_core::tailwind::state::FOCUSED | nsh_core::tailwind::state::FOCUS_VISIBLE,
    );
    settle(&mut core, &mut tree, 1);
    assert_eq!(
        tree.styles[&visual].4, 2.0,
        "keyboard focus draws the 2 DIP ring"
    );
    assert_eq!(
        tree.styles[&visual].0, rest.0,
        "focus does not fill the button"
    );
}

#[test]
fn high_contrast_header_close_uses_highlight_pressed_stroke() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<ContrastHeaderCloseTip>(|| ()));
    settle(&mut core, &mut tree, 4);
    let close = tree.by_label("Close").expect("header close button");
    let visual = inset_close_visual(&tree, close);
    let rest = tree.styles[&visual];
    assert_eq!(rest.0, rest.1);
    assert_eq!((rest.2, rest.3), (1.0, BUTTON_RADIUS));

    core.set_states(close, nsh_core::tailwind::state::HOVERED);
    settle(&mut core, &mut tree, 1);
    let hover = tree.styles[&visual];
    assert_ne!(hover.1, rest.1, "high contrast hover border is Highlight");

    core.set_states(close, nsh_core::tailwind::state::PRESSED);
    settle(&mut core, &mut tree, 1);
    let pressed = tree.styles[&visual];
    assert_eq!(pressed.0, hover.0, "pressed fill stays HighlightText");
    assert_eq!(pressed.1, hover.1, "pressed border stays Highlight");
}

#[test]
fn teaching_tip_border_uses_surface_stroke_color_default() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<HeaderCloseTip>(|| ()));
    settle(&mut core, &mut tree, 4);
    let root = tree.by_label("Header close").expect("tip content root");
    let style = tree.styles[&root];
    assert_eq!(style.2, 1.0);
    assert_eq!(style.1, Color::rgba(117, 117, 117, 102));
}

#[test]
fn light_dismiss_tip_closes_on_escape_with_light_dismiss_reason() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<LightDismissTip>(|| ()));
    settle(&mut core, &mut tree, 4);
    assert!(tree.has_text("Transient"));
    assert!(tree.has_text("open=true reason=none"));
    // The footer action is focused when a light-dismiss tip opens; the
    // alternate header close is hidden because light dismiss is enabled.
    assert!(tree.by_label("Action").is_some());
    assert!(tree.by_label("Close").is_none());

    // Escape cancels the overlay and dismisses with LightDismiss.
    assert!(core.component_event(
        ROOT_ID,
        EventKind::KeyCommand,
        &EventPayload::Value(PayloadValue::Number(
            nsh_core::keymap::OVERLAY_ESCAPE as f64
        ))
    ));
    settle(&mut core, &mut tree, 4);
    assert!(tree.has_text("open=false reason=light-dismiss"));
    assert!(!tree.has_text("Transient"));
}

#[test]
fn tip_that_does_not_fit_raises_closing_and_closed_then_closes() {
    let mut core = small_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<DoesNotFitTip>(|| ()));
    settle(&mut core, &mut tree, 4);
    // Closing's cancel return is ignored for the does-not-fit path.
    assert!(tree.has_text("closing(programmatic);closed(programmatic);open(false);"));
    assert!(!tree.has_text("Too big"));
}

#[test]
fn targeted_tip_opens_and_reports_opened_once() {
    let mut core = test_core();
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<TargetedTip>(|| ()));
    settle(&mut core, &mut tree, 6);
    assert!(tree.has_text("Targeted"));
    assert!(tree.has_text("With a tail"));
    assert!(tree.has_text("opened=1"));
}

fn tip_wrapper_x(tree: &Tree) -> Option<f32> {
    tree.frames
        .iter()
        .filter(|(_, (width, height))| (*width - 336.0).abs() < 0.5 && (*height - 62.0).abs() < 0.5)
        .filter_map(|(id, _)| tree.origins.get(id))
        // The positioned wrapper sits at the target's vertical centre; the
        // nested scale/content frames stay at fixed offsets around zero.
        .find(|(_, y)| *y > 100.0)
        .map(|(x, _)| *x)
}

#[test]
fn cached_placement_is_revalidated_when_target_moves_or_window_resizes() {
    let mut core = Core::new(
        ApproxTextEngine,
        Size {
            width: Points(800.0),
            height: Points(600.0),
        },
    );
    let mut tree = Tree::default();
    core.mount_root(&Root::new::<MovableTargetTip>(|| ()));
    settle(&mut core, &mut tree, 8);
    assert!(tree.has_text("Movable"));
    // Target at x=40, preferred Right: the tip opens to the right of it.
    assert_eq!(tip_wrapper_x(&tree), Some(120.0));

    // Moving the target to the right edge invalidates the cached Right
    // placement; the fallback order picks Left and repositions the tip.
    let move_target = tree.by_label("MoveTarget").expect("move target");
    assert!(core.component_event(move_target, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree, 8);
    assert!(tree.has_text("Movable"));
    assert_eq!(tip_wrapper_x(&tree), Some(314.0));

    // Move the target back and shrink the window until no direction fits:
    // the cached Right placement must not keep the tip open or clipped.
    let reset_target = tree.by_label("ResetTarget").expect("reset target");
    assert!(core.component_event(reset_target, EventKind::Press, &EventPayload::None));
    settle(&mut core, &mut tree, 8);
    assert_eq!(tip_wrapper_x(&tree), Some(120.0));
    core.set_viewport(Size {
        width: Points(300.0),
        height: Points(300.0),
    });
    settle(&mut core, &mut tree, 8);
    assert!(!tree.has_text("Movable"));
    assert_eq!(tip_wrapper_x(&tree), None);
}
