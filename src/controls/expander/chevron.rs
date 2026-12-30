//! WinUI's `AnimatedChevronUpDownSmallVisualSource` and the `AnimatedIcon`
//! state machine that drives it.
//!
//! The Expander swaps between six states (`Normal`, `PointerOver` and
//! `Pressed`, each with an `Off` and `On` suffix) by seeking a single Lottie
//! timeline. The generated visual source stores the full 260 frame timeline
//! and each transition as a pair of markers; the icon starts an animation
//! from one marker to the other. This module keeps the same timeline, the
//! same marker slicing (including the renormalized Bézier subcurves when a
//! marker cuts through a keyframe segment) and the same `QueueOne` queue.

use std::collections::VecDeque;

use nsh_core::prelude::*;

use super::{ExpandDirection, Interaction};

/// The 12 DIP chevron path, at the canonical `(24, 24)` Lottie offset.
pub(super) const CHEVRON_ICON: &str = include_str!("../../../assets/expander-chevron.svg");

const FRAMES: f32 = 260.0;
const FRAME_MS: f32 = 1000.0 / 60.0;
/// `AnimatedIcon::PlaySegment`: segments shorter than 20 ms cut to the end.
const MIN_SEGMENT_MS: f32 = 20.0;
/// `AnimatedIcon::m_queueLength`.
const QUEUE_LENGTH: usize = 4;

const B0: (f32, f32, f32, f32) = (0.167, 0.167, 0.0, 1.0);
const B1: (f32, f32, f32, f32) = (0.85, 0.0, 0.75, 1.0);
const B2: (f32, f32, f32, f32) = (0.35, 0.0, 0.0, 1.0);
const B3: (f32, f32, f32, f32) = (0.85, 0.0, 0.45, 1.0);

/// The easing attached to the keyframe ending a Lottie segment. In
/// Composition a keyframe's easing shapes the segment arriving at it; the
/// `Hold` functions keep the previous value until the target keyframe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LottieEase {
    Hold,
    B0,
    B1,
    B2,
    B3,
}

impl LottieEase {
    fn bezier(self) -> Option<(f32, f32, f32, f32)> {
        match self {
            LottieEase::Hold => None,
            LottieEase::B0 => Some(B0),
            LottieEase::B1 => Some(B1),
            LottieEase::B2 => Some(B2),
            LottieEase::B3 => Some(B3),
        }
    }
}

#[derive(Clone, Copy)]
struct LottieKey {
    frame: f32,
    value: f32,
    ease: LottieEase,
}

#[derive(Clone, Copy)]
struct LottieOffsetKey {
    frame: f32,
    x: f32,
    y: f32,
    ease: LottieEase,
}

const ROT_KEYS: &[LottieKey] = &[
    LottieKey {
        frame: 0.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 15.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 25.0,
        value: 0.0,
        ease: LottieEase::B0,
    },
    LottieKey {
        frame: 30.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 40.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 50.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 65.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 75.0,
        value: 180.0,
        ease: LottieEase::B0,
    },
    LottieKey {
        frame: 80.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 90.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 100.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 109.0,
        value: 0.0,
        ease: LottieEase::B0,
    },
    LottieKey {
        frame: 110.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 120.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 130.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 139.0,
        value: 180.0,
        ease: LottieEase::B0,
    },
    LottieKey {
        frame: 140.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 150.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 160.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 169.0,
        value: 0.0,
        ease: LottieEase::B0,
    },
    LottieKey {
        frame: 170.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 175.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 185.0,
        value: 0.0,
        ease: LottieEase::B0,
    },
    LottieKey {
        frame: 190.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 195.0,
        value: 180.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 205.0,
        value: 0.0,
        ease: LottieEase::B0,
    },
    LottieKey {
        frame: 210.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 219.0,
        value: 180.0,
        ease: LottieEase::B0,
    },
    LottieKey {
        frame: 220.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 225.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 235.0,
        value: 180.0,
        ease: LottieEase::B0,
    },
    LottieKey {
        frame: 240.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 245.0,
        value: 0.0,
        ease: LottieEase::Hold,
    },
    LottieKey {
        frame: 255.0,
        value: 180.0,
        ease: LottieEase::B0,
    },
];

const OFFSET_KEYS: &[LottieOffsetKey] = &[
    LottieOffsetKey {
        frame: 0.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 10.0,
        x: 24.0,
        y: 26.0,
        ease: LottieEase::B0,
    },
    LottieOffsetKey {
        frame: 15.0,
        x: 24.0,
        y: 18.0,
        ease: LottieEase::B1,
    },
    LottieOffsetKey {
        frame: 29.0,
        x: 24.171,
        y: 23.923,
        ease: LottieEase::B2,
    },
    LottieOffsetKey {
        frame: 30.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 40.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 49.0,
        x: 24.0,
        y: 26.0,
        ease: LottieEase::B0,
    },
    LottieOffsetKey {
        frame: 50.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 60.0,
        x: 24.0,
        y: 22.0,
        ease: LottieEase::B0,
    },
    LottieOffsetKey {
        frame: 65.0,
        x: 24.0,
        y: 30.0,
        ease: LottieEase::B3,
    },
    LottieOffsetKey {
        frame: 79.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::B2,
    },
    LottieOffsetKey {
        frame: 90.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 99.0,
        x: 24.0,
        y: 22.0,
        ease: LottieEase::B0,
    },
    LottieOffsetKey {
        frame: 100.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 120.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 129.0,
        x: 24.0,
        y: 26.0,
        ease: LottieEase::B0,
    },
    LottieOffsetKey {
        frame: 130.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 150.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 159.0,
        x: 24.0,
        y: 22.0,
        ease: LottieEase::B0,
    },
    LottieOffsetKey {
        frame: 160.0,
        x: 24.0,
        y: 26.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 169.0,
        x: 24.0,
        y: 22.0,
        ease: LottieEase::B0,
    },
    LottieOffsetKey {
        frame: 170.0,
        x: 24.0,
        y: 26.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 175.0,
        x: 24.0,
        y: 18.0,
        ease: LottieEase::B1,
    },
    LottieOffsetKey {
        frame: 189.0,
        x: 24.171,
        y: 23.923,
        ease: LottieEase::B2,
    },
    LottieOffsetKey {
        frame: 190.0,
        x: 24.0,
        y: 26.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 195.0,
        x: 24.0,
        y: 18.0,
        ease: LottieEase::B1,
    },
    LottieOffsetKey {
        frame: 209.0,
        x: 24.171,
        y: 23.923,
        ease: LottieEase::B2,
    },
    LottieOffsetKey {
        frame: 210.0,
        x: 24.0,
        y: 22.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 219.0,
        x: 24.0,
        y: 26.0,
        ease: LottieEase::B0,
    },
    LottieOffsetKey {
        frame: 220.0,
        x: 24.0,
        y: 22.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 225.0,
        x: 24.0,
        y: 30.0,
        ease: LottieEase::B3,
    },
    LottieOffsetKey {
        frame: 239.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::B2,
    },
    LottieOffsetKey {
        frame: 240.0,
        x: 24.0,
        y: 22.0,
        ease: LottieEase::Hold,
    },
    LottieOffsetKey {
        frame: 245.0,
        x: 24.0,
        y: 30.0,
        ease: LottieEase::B3,
    },
    LottieOffsetKey {
        frame: 259.0,
        x: 24.0,
        y: 24.0,
        ease: LottieEase::B2,
    },
];

/// Marker start and end progress, sorted by marker name as the visual
/// source's `std::map` iteration is.
const MARKERS: &[(&str, f64, f64)] = &[
    (
        "NormalOnToNormalOff",
        0.000_000_000_000_000,
        0.111_730_769_230_769,
    ),
    (
        "NormalOnToPointerOverOn",
        0.115_576_923_076_923,
        0.150_192_307_692_308,
    ),
    (
        "NormalOnToPressedOn",
        0.154_038_461_538_462,
        0.188_653_846_153_846,
    ),
    (
        "NormalOffToNormalOn",
        0.192_500_000_000_000,
        0.304_038_461_538_462,
    ),
    (
        "NormalOffToPointerOverOff",
        0.307_884_615_384_615,
        0.342_500_000_000_000,
    ),
    (
        "NormalOffToPressedOff",
        0.346_346_153_846_154,
        0.380_961_538_461_538,
    ),
    (
        "PointerOverOnToPointerOverOff",
        0.384_807_692_307_692,
        0.419_423_076_923_077,
    ),
    (
        "PointerOverOnToNormalOn",
        0.423_269_230_769_231,
        0.457_884_615_384_615,
    ),
    (
        "PointerOverOnToPressedOn",
        0.461_730_769_230_769,
        0.496_346_153_846_154,
    ),
    (
        "PointerOverOffToPointerOverOn",
        0.500_192_307_692_308,
        0.534_807_692_307_692,
    ),
    (
        "PointerOverOffToNormalOff",
        0.538_653_846_153_846,
        0.573_269_230_769_231,
    ),
    (
        "PointerOverOffToPressedOff",
        0.577_115_384_615_385,
        0.611_730_769_230_769,
    ),
    (
        "PressedOnToPressedOff",
        0.615_576_923_076_923,
        0.650_192_307_692_308,
    ),
    (
        "PressedOnToPointerOverOff",
        0.654_038_461_538_462,
        0.727_115_384_615_385,
    ),
    (
        "PressedOnToNormalOff",
        0.730_961_538_461_539,
        0.804_038_461_538_462,
    ),
    (
        "PressedOffToPressedOn",
        0.807_884_615_384_615,
        0.842_500_000_000_000,
    ),
    (
        "PressedOffToPointerOverOn",
        0.846_346_153_846_154,
        0.919_423_076_923_077,
    ),
    (
        "PressedOffToNormalOn",
        0.923_269_230_769_231,
        0.996_346_153_846_154,
    ),
];

/// The six states `AnimatedIcon.State` uses for the Expander chevron.
/// `On`/`Off` names the chevron's orientation, not the expanded value: in a
/// down Expander `On` is expanded (up chevron), in an up Expander `On` is
/// collapsed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChevronState {
    NormalOff,
    NormalOn,
    PointerOverOff,
    PointerOverOn,
    PressedOff,
    PressedOn,
}

impl ChevronState {
    #[cfg(test)]
    const ALL: [Self; 6] = [
        Self::NormalOff,
        Self::NormalOn,
        Self::PointerOverOff,
        Self::PointerOverOn,
        Self::PressedOff,
        Self::PressedOn,
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::NormalOff => "NormalOff",
            Self::NormalOn => "NormalOn",
            Self::PointerOverOff => "PointerOverOff",
            Self::PointerOverOn => "PointerOverOn",
            Self::PressedOff => "PressedOff",
            Self::PressedOn => "PressedOn",
        }
    }
}

/// The Expander header's CommonStates mapped to the `AnimatedIcon.State`
/// attached property. Disabled uses the `Normal` prefix, as the templates'
/// `Disabled` and `CheckedDisabled` states do.
pub(super) fn state_for(
    direction: ExpandDirection,
    expanded: bool,
    interaction: Interaction,
) -> ChevronState {
    let on = match direction {
        ExpandDirection::Down => expanded,
        ExpandDirection::Up => !expanded,
    };
    let prefix = if interaction == Interaction::Disabled {
        Interaction::Normal
    } else {
        interaction
    };
    match (prefix, on) {
        (Interaction::Normal, false) => ChevronState::NormalOff,
        (Interaction::Normal, true) => ChevronState::NormalOn,
        (Interaction::Hover, false) => ChevronState::PointerOverOff,
        (Interaction::Hover, true) => ChevronState::PointerOverOn,
        (Interaction::Pressed, false) => ChevronState::PressedOff,
        (Interaction::Pressed, true) => ChevronState::PressedOn,
        (Interaction::Disabled, _) => unreachable!("disabled maps to Normal"),
    }
}

/// The chevron's rendered pose: rotation in degrees around the 12 DIP icon
/// centre, and an offset in DIP from the icon's centre cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ChevronPose {
    pub rotation: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

/// The Lottie keyframe channel accessor, with offset values converted from
/// 48-space Lottie units to DIP offsets from the canonical `(24, 24)`.
trait Channel: Copy {
    fn frame(self) -> f32;
    fn ease(self) -> LottieEase;
    fn value(self, component: usize) -> f32;
}

impl Channel for LottieKey {
    fn frame(self) -> f32 {
        self.frame
    }

    fn ease(self) -> LottieEase {
        self.ease
    }

    fn value(self, _component: usize) -> f32 {
        self.value
    }
}

impl Channel for LottieOffsetKey {
    fn frame(self) -> f32 {
        self.frame
    }

    fn ease(self) -> LottieEase {
        self.ease
    }

    fn value(self, component: usize) -> f32 {
        let raw = if component == 0 { self.x } else { self.y };
        (raw - 24.0) * 0.25
    }
}

const OFFSET_COMPONENT_X: usize = 0;
const OFFSET_COMPONENT_Y: usize = 1;
const ROTATION_COMPONENT: usize = 0;

fn cubic_axis(u: f32, p1: f32, p2: f32) -> f32 {
    let inv = 1.0 - u;
    3.0 * inv * inv * u * p1 + 3.0 * inv * u * u * p2 + u * u * u
}

/// Solves the cubic Bézier's x coordinate for parameter `u`. The four
/// Lottie curves have a monotone x, so bisection is sufficient and exact to
/// float precision.
fn solve_x(x1: f32, x2: f32, x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..40 {
        let mid = (lo + hi) * 0.5;
        if cubic_axis(mid, x1, x2) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (lo + hi) * 0.5
}

fn easing_progress(ease: LottieEase, t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    match ease {
        LottieEase::Hold => 0.0,
        _ => {
            let (x1, y1, x2, y2) = ease.bezier().expect("bezier easing");
            let u = solve_x(x1, x2, t);
            cubic_axis(u, y1, y2)
        }
    }
}

fn eval_channel<K: Channel>(keys: &[K], frame: f32, component: usize) -> f32 {
    const EPS: f32 = 1e-3;
    if frame <= keys[0].frame() {
        return keys[0].value(component);
    }
    let last = keys[keys.len() - 1];
    if frame >= last.frame() {
        return last.value(component);
    }
    for i in 0..keys.len() - 1 {
        let a = keys[i];
        let b = keys[i + 1];
        if frame < a.frame() - EPS || frame > b.frame() + EPS {
            continue;
        }
        if frame <= a.frame() + EPS {
            return a.value(component);
        }
        if frame >= b.frame() - EPS {
            return b.value(component);
        }
        let span = b.frame() - a.frame();
        let t = (frame - a.frame()) / span;
        let progress = easing_progress(b.ease(), t);
        let (from, to) = (a.value(component), b.value(component));
        return from + (to - from) * progress;
    }
    last.value(component)
}

fn pose_at_progress(progress: f64) -> ChevronPose {
    let frame = (progress * FRAMES as f64) as f32;
    ChevronPose {
        rotation: eval_channel(ROT_KEYS, frame, ROTATION_COMPONENT),
        offset_x: eval_channel(OFFSET_KEYS, frame, OFFSET_COMPONENT_X),
        offset_y: eval_channel(OFFSET_KEYS, frame, OFFSET_COMPONENT_Y),
    }
}

fn marker(from: ChevronState, to: ChevronState) -> Option<(f64, f64)> {
    MARKERS.iter().find_map(|&(name, start, end)| {
        let (a, b) = name.split_once("To")?;
        (a == from.name() && b == to.name()).then_some((start, end))
    })
}

/// `AnimatedIcon`'s fallback when no marker names the transition: cut to the
/// end of the first marker (in sorted map order) that ends in `state`.
fn canonical_progress(state: ChevronState) -> f64 {
    MARKERS
        .iter()
        .filter_map(|&(name, _, end)| {
            let (_, to) = name.split_once("To")?;
            (to == state.name()).then_some((name, end))
        })
        .min_by(|a, b| a.0.cmp(b.0))
        .map(|(_, end)| end)
        .expect("every chevron state has an incoming marker")
}

fn canonical_pose(state: ChevronState) -> ChevronPose {
    pose_at_progress(canonical_progress(state))
}

fn transition_end(from: ChevronState, to: ChevronState) -> Option<ChevronPose> {
    marker(from, to).map(|(_, end)| pose_at_progress(end))
}

fn lerp_point(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

type Cubic = [(f32, f32); 4];

/// Splits a cubic Bézier at parameter `u` with De Casteljau's algorithm.
fn split_cubic(p: Cubic, u: f32) -> (Cubic, Cubic) {
    let p01 = lerp_point(p[0], p[1], u);
    let p12 = lerp_point(p[1], p[2], u);
    let p23 = lerp_point(p[2], p[3], u);
    let p012 = lerp_point(p01, p12, u);
    let p123 = lerp_point(p12, p23, u);
    let p0123 = lerp_point(p012, p123, u);
    ([p[0], p01, p012, p0123], [p0123, p123, p23, p[3]])
}

/// The control points of `ease` after restricting its time axis to
/// `[t0, t1]`, normalized back to a `cubic-bezier()` from `(0, 0)` to
/// `(1, 1)`. NSH plays keyframes from the offset they start at, so a marker
/// starting inside a Lottie curve needs the renormalized subcurve.
fn restrict_easing(ease: LottieEase, t0: f32, t1: f32) -> Easing {
    let Some((x1, y1, x2, y2)) = ease.bezier() else {
        return Easing::Steps(1, StepPosition::JumpEnd);
    };
    let (t0, t1) = (t0.clamp(0.0, 1.0), t1.clamp(0.0, 1.0));
    if t0 <= 1e-6 && t1 >= 1.0 - 1e-6 {
        return Easing::Bezier(x1, y1, x2, y2);
    }
    if t1 - t0 <= 1e-6 {
        return Easing::Linear;
    }
    let u0 = solve_x(x1, x2, t0);
    let u1 = solve_x(x1, x2, t1);
    let curve = [(0.0, 0.0), (x1, y1), (x2, y2), (1.0, 1.0)];
    let (right_start, right) = if u0 <= 1e-6 {
        (0.0_f32, curve)
    } else {
        (u0, split_cubic(curve, u0).1)
    };
    let local_end = ((u1 - right_start) / (1.0 - right_start)).clamp(0.0, 1.0);
    let sub = if local_end >= 1.0 - 1e-6 {
        right
    } else {
        split_cubic(right, local_end).0
    };
    let (q0, q1, q2, q3) = (sub[0], sub[1], sub[2], sub[3]);
    let (dx, dy) = (q3.0 - q0.0, q3.1 - q0.1);
    if dx.abs() < 1e-6 || dy.abs() < 1e-6 {
        return Easing::Linear;
    }
    Easing::Bezier(
        ((q1.0 - q0.0) / dx).clamp(0.0, 1.0),
        (q1.1 - q0.1) / dy,
        ((q2.0 - q0.0) / dx).clamp(0.0, 1.0),
        (q2.1 - q0.1) / dy,
    )
}

fn interval_easing<K: Channel>(keys: &[K], start: f32, end: f32) -> Easing {
    const EPS: f32 = 1e-3;
    for i in 0..keys.len() - 1 {
        let a = keys[i].frame();
        let b = keys[i + 1].frame();
        if start >= a - EPS && end <= b + EPS {
            let span = b - a;
            let t0 = ((start - a) / span).clamp(0.0, 1.0);
            let t1 = ((end - a) / span).clamp(0.0, 1.0);
            return restrict_easing(keys[i + 1].ease(), t0, t1);
        }
    }
    Easing::Linear
}

fn slice_channel<K: Channel>(keys: &[K], start: f32, end: f32, component: usize) -> Vec<Keyframe> {
    const EPS: f32 = 1e-3;
    let mut breakpoints = vec![start];
    for key in keys {
        let frame = key.frame();
        if frame > start + EPS && frame < end - EPS {
            breakpoints.push(frame);
        }
    }
    breakpoints.push(end);
    let span = end - start;
    let last = breakpoints.len() - 1;
    let mut frames = Vec::with_capacity(breakpoints.len());
    for (i, &frame) in breakpoints.iter().enumerate() {
        let value = eval_channel(keys, frame, component);
        if i == last {
            frames.push(Keyframe::at(1.0, value));
        } else {
            let easing = interval_easing(keys, frame, breakpoints[i + 1]);
            frames.push(Keyframe::at((frame - start) / span, value).ease(easing));
        }
    }
    frames
}

/// One marker segment as NSH keyframes for the three independent channels
/// the generated visual binds to the sprite: rotation, offset x and offset y.
/// All three run the marker's full duration, even when constant, so the
/// queue's completion always waits for the segment.
#[derive(Clone, Debug)]
pub(super) struct ChevronPlan {
    pub duration_ms: f32,
    pub rotation: Vec<Keyframe>,
    pub offset_x: Vec<Keyframe>,
    pub offset_y: Vec<Keyframe>,
    pub end: ChevronPose,
}

fn transition_plan(from: ChevronState, to: ChevronState) -> Option<ChevronPlan> {
    let (start_progress, end_progress) = marker(from, to)?;
    let start_frame = (start_progress * FRAMES as f64) as f32;
    let end_frame = (end_progress * FRAMES as f64) as f32;
    Some(ChevronPlan {
        duration_ms: (end_frame - start_frame) * FRAME_MS,
        rotation: slice_channel(ROT_KEYS, start_frame, end_frame, ROTATION_COMPONENT),
        offset_x: slice_channel(OFFSET_KEYS, start_frame, end_frame, OFFSET_COMPONENT_X),
        offset_y: slice_channel(OFFSET_KEYS, start_frame, end_frame, OFFSET_COMPONENT_Y),
        end: pose_at_progress(end_progress),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChevronStart {
    id: u64,
    from: ChevronState,
    to: ChevronState,
}

/// The `QueueOne` state machine of `AI_AnimatedIcon.cpp`, independent of
/// animation playback so the queue rules can be tested directly.
struct ChevronMachine {
    current: ChevronState,
    requested: ChevronState,
    running: bool,
    pending: VecDeque<ChevronState>,
    generation: u64,
}

impl ChevronMachine {
    fn new(initial: ChevronState) -> Self {
        Self {
            current: initial,
            requested: initial,
            running: false,
            pending: VecDeque::new(),
            generation: 0,
        }
    }

    fn start(&mut self, to: ChevronState) -> ChevronStart {
        let from = self.current;
        self.current = to;
        self.running = true;
        self.generation = self.generation.wrapping_add(1);
        ChevronStart {
            id: self.generation,
            from,
            to,
        }
    }

    /// Receives an `AnimatedIcon.State` change. A transition to the same
    /// value is silent; while an animation runs, states queue and a full
    /// queue starts its oldest transition at once.
    fn request(&mut self, state: ChevronState) -> Option<ChevronStart> {
        if state == self.requested {
            return None;
        }
        self.requested = state;
        if !self.running {
            return Some(self.start(state));
        }
        let mut started = None;
        if self.pending.len() >= QUEUE_LENGTH {
            let front = self.pending.pop_front().expect("full chevron queue");
            started = Some(self.start(front));
        }
        self.pending.push_back(state);
        started
    }

    /// Called when the animation started with `id` completes. A stale
    /// completion (one replaced by a new transition) is ignored; otherwise
    /// the queue's front starts next and the machine stops when it empties.
    fn finish(&mut self, id: u64) -> Option<ChevronStart> {
        if id != self.generation {
            return None;
        }
        if let Some(next) = self.pending.pop_front() {
            Some(self.start(next))
        } else {
            self.running = false;
            None
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct ChevronMotion {
    pub rotation: AnimatedValue,
    pub offset_x: AnimatedValue,
    pub offset_y: AnimatedValue,
    state: Stored<ChevronMachine>,
    owner: Owner,
    reduced: bool,
}

impl ChevronMotion {
    /// Creates the three animated channels at the canonical pose of
    /// `initial`, the pose `AnimatedIcon` cuts to for an unmarked state.
    pub(super) fn new(reduced: bool, initial: ChevronState) -> Self {
        let pose = canonical_pose(initial);
        Self {
            rotation: animated_value(pose.rotation),
            offset_x: animated_value(pose.offset_x),
            offset_y: animated_value(pose.offset_y),
            state: stored(ChevronMachine::new(initial)),
            owner: Owner::current(),
            reduced,
        }
    }

    pub(super) fn update(self, target: ChevronState) {
        if self.reduced {
            self.snap(target);
        } else if let Some(start) = self.state.with(|machine| machine.request(target)) {
            self.begin(start);
        }
    }

    fn cut(self, pose: ChevronPose) {
        self.rotation.stop();
        self.offset_x.stop();
        self.offset_y.stop();
        self.rotation.set(pose.rotation);
        self.offset_x.set(pose.offset_x);
        self.offset_y.set(pose.offset_y);
    }

    /// Reduced motion: jump to the marker end pose (or the fallback pose
    /// when the pair has no marker), drop the queue and cancel any playback.
    fn snap(self, target: ChevronState) {
        let pose = self.state.with(|machine| {
            if machine.requested == target && !machine.running && machine.pending.is_empty() {
                return None;
            }
            let from = machine.current;
            let pose = transition_end(from, target).unwrap_or_else(|| canonical_pose(target));
            machine.current = target;
            machine.requested = target;
            machine.running = false;
            machine.pending.clear();
            machine.generation = machine.generation.wrapping_add(1);
            Some(pose)
        });
        if let Some(pose) = pose {
            self.cut(pose);
        }
    }

    fn begin(self, start: ChevronStart) {
        let Some(plan) = transition_plan(start.from, start.to) else {
            // No marker for this directory of states: cut to the first
            // marker ending in the target state, as AnimatedIcon does.
            self.cut(canonical_pose(start.to));
            self.advance(start.id);
            return;
        };
        if plan.duration_ms < MIN_SEGMENT_MS {
            self.cut(plan.end);
            self.advance(start.id);
            return;
        }
        self.play(start, plan);
    }

    /// Completes the transition `id` immediately and drains queued states
    /// until one needs real playback.
    fn advance(self, id: u64) {
        let mut id = id;
        loop {
            let Some(step) = self.state.with(|machine| machine.finish(id)) else {
                return;
            };
            match transition_plan(step.from, step.to) {
                Some(plan) if plan.duration_ms >= MIN_SEGMENT_MS => {
                    self.play(step, plan);
                    return;
                }
                Some(plan) => {
                    self.cut(plan.end);
                    id = step.id;
                }
                None => {
                    self.cut(canonical_pose(step.to));
                    id = step.id;
                }
            }
        }
    }

    fn play(self, start: ChevronStart, plan: ChevronPlan) {
        let duration_ms = plan.duration_ms;
        let timing = KeyframeTiming::new(duration_ms).easing(Easing::Linear);
        self.rotation.stop();
        self.offset_x.stop();
        self.offset_y.stop();
        let rotation_end = self.rotation.keyframes(plan.rotation, timing);
        let _ = self.offset_x.keyframes(plan.offset_x, timing);
        let _ = self.offset_y.keyframes(plan.offset_y, timing);
        let id = start.id;
        // Keep the continuation with the component: the state effect that
        // starts a transition could otherwise cancel a task it owns.
        self.owner.run(|| {
            spawn(async move {
                if !rotation_end.await {
                    return;
                }
                if let Some(next) = self.state.with(|machine| machine.finish(id)) {
                    self.begin(next);
                }
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32, tolerance: f32) {
        assert!(
            (a - b).abs() <= tolerance,
            "{a} is not {b} within {tolerance}"
        );
    }

    fn key_near(key: &Keyframe, offset: f32, value: f32, tolerance: f32) -> bool {
        key.offset.is_some_and(|o| (o - offset).abs() <= tolerance)
            && (key.value - value).abs() <= tolerance
    }

    #[test]
    fn markers_are_the_eighteen_winui_transitions_with_unique_names() {
        assert_eq!(MARKERS.len(), 18);
        let names: std::collections::HashSet<_> = MARKERS.iter().map(|m| m.0).collect();
        assert_eq!(names.len(), MARKERS.len(), "marker names unique");
        assert!(
            MARKERS
                .windows(2)
                .all(|w| w[0].1 < w[0].2 && w[0].2 < w[1].1),
            "markers are ordered by progress"
        );
        let mut pairs = 0;
        for from in ChevronState::ALL {
            for to in ChevronState::ALL {
                if let Some((start, end)) = marker(from, to) {
                    assert!(start < end);
                    pairs += 1;
                }
            }
        }
        assert_eq!(pairs, 18);
        // The four missing pairs use the fallback cut.
        for (from, to) in [
            (ChevronState::PressedOff, ChevronState::NormalOff),
            (ChevronState::PressedOff, ChevronState::PointerOverOff),
            (ChevronState::PressedOn, ChevronState::NormalOn),
            (ChevronState::PressedOn, ChevronState::PointerOverOn),
        ] {
            assert_eq!(marker(from, to), None, "{} -> {}", from.name(), to.name());
        }
    }

    #[test]
    fn canonical_poses_match_the_first_marker_ending_in_each_state() {
        let cases = [
            (ChevronState::NormalOff, 0.0, 0.042_749_9, -0.019_249_9),
            (ChevronState::NormalOn, 180.0, 0.0, 0.0),
            (ChevronState::PointerOverOff, 0.0, 0.0, 0.0),
            (ChevronState::PointerOverOn, 180.0, 0.0, 0.0),
            (ChevronState::PressedOff, 0.0, 0.0, -0.5),
            (ChevronState::PressedOn, 180.0, 0.0, 0.5),
        ];
        for (state, rotation, x, y) in cases {
            let pose = canonical_pose(state);
            near(pose.rotation, rotation, 1e-4);
            near(pose.offset_x, x, 1e-4);
            near(pose.offset_y, y, 1e-4);
        }
    }

    #[test]
    fn normal_oriented_transition_bounces_through_the_lottie_keyframes() {
        let plan = transition_plan(ChevronState::NormalOn, ChevronState::NormalOff).unwrap();
        near(plan.duration_ms, 484.166_7, 0.01);
        // Rotation holds 180 through frame 15, eases to 0 at frame 25, then
        // holds because frame 30's keyframe is a step.
        let rot = &plan.rotation;
        assert_eq!(rot.len(), 4);
        assert!(key_near(&rot[0], 0.0, 180.0, 1e-3));
        assert_eq!(rot[0].easing, Some(Easing::Steps(1, StepPosition::JumpEnd)));
        assert!(key_near(&rot[1], 15.0 / 29.05, 180.0, 1e-3));
        assert_eq!(rot[1].easing, Some(Easing::Bezier(B0.0, B0.1, B0.2, B0.3)));
        assert!(key_near(&rot[2], 25.0 / 29.05, 0.0, 1e-3));
        assert_eq!(rot[2].easing, Some(Easing::Steps(1, StepPosition::JumpEnd)));
        assert!(key_near(&rot[3], 1.0, 0.0, 1e-3));
        assert_eq!(rot[3].offset, Some(1.0));
        // Offset y: 24 -> 26 (B0), 26 -> 18 (B1), 18 -> 23.923 (B2), hold.
        let y = &plan.offset_y;
        assert_eq!(y.len(), 5);
        assert!(key_near(&y[0], 0.0, 0.0, 1e-4));
        assert!(key_near(&y[1], 10.0 / 29.05, 0.5, 1e-4));
        assert_eq!(y[1].easing, Some(Easing::Bezier(B1.0, B1.1, B1.2, B1.3)));
        assert!(key_near(&y[2], 15.0 / 29.05, -1.5, 1e-4));
        assert_eq!(y[2].easing, Some(Easing::Bezier(B2.0, B2.1, B2.2, B2.3)));
        assert!(key_near(&y[3], 29.0 / 29.05, -0.019_249_9, 1e-4));
        assert_eq!(y[3].easing, Some(Easing::Steps(1, StepPosition::JumpEnd)));
        assert!(key_near(&y[4], 1.0, -0.019_249_9, 1e-4));
        // Offset x shifts from 24 to 24.171 late in the marker (frame 29).
        assert!(plan.offset_x.iter().all(|k| k.value.abs() < 0.043));
        near(
            plan.offset_x.last().unwrap().value,
            (24.171 - 24.0) * 0.25,
            1e-4,
        );
        near(plan.end.rotation, 0.0, 1e-4);
        near(plan.end.offset_x, (24.171 - 24.0) * 0.25, 1e-4);
        near(plan.end.offset_y, -0.019_25, 1e-4);
    }

    #[test]
    fn hover_transitions_keep_their_full_duration_when_static() {
        let plan = transition_plan(ChevronState::NormalOff, ChevronState::PointerOverOff).unwrap();
        near(plan.duration_ms, 150.0, 0.001);
        for frames in [&plan.rotation, &plan.offset_x, &plan.offset_y] {
            assert_eq!(frames.len(), 2);
            assert!(key_near(&frames[0], 0.0, frames[0].value, 0.0));
            assert!(key_near(&frames[1], 1.0, frames[0].value, 0.0));
        }
        // Pressing moves only y, from 24 to 22 (0 to -0.5 DIP). The marker
        // starts 0.05 frames into the 90..99 segment, so it starts just
        // past the hold value.
        let plan = transition_plan(ChevronState::NormalOff, ChevronState::PressedOff).unwrap();
        near(plan.duration_ms, 150.0, 0.001);
        let (start, _) = marker(ChevronState::NormalOff, ChevronState::PressedOff).unwrap();
        let start_y = pose_at_progress(start).offset_y;
        assert!(start_y.abs() < 0.01);
        assert!(key_near(&plan.offset_y[0], 0.0, start_y, 1e-5));
        let last = plan.offset_y.last().unwrap();
        assert!(key_near(last, 1.0, -0.5, 1e-4));
        // The segment is the B0 curve restricted to the marker's 0.05 lag
        // into frame 90.
        let start_frame = (start * FRAMES as f64) as f32;
        let t0 = ((start_frame - 90.0) / 9.0).clamp(0.0, 1.0);
        assert_eq!(
            plan.offset_y[0].easing,
            Some(restrict_easing(LottieEase::B0, t0, 1.0))
        );
    }

    #[test]
    fn a_marker_cutting_a_bezier_keeps_the_same_curve_shape() {
        // PressedOnToPointerOverOff starts 0.05 frames into frame 170 and
        // runs the B1 y segment from frame 170.05 to 175.
        let plan = transition_plan(ChevronState::PressedOn, ChevronState::PointerOverOff).unwrap();
        near(plan.duration_ms, 316.666_7, 0.01);
        let y = &plan.offset_y;
        let Some(Easing::Bezier(x1, y1, x2, y2)) = y[0].easing else {
            panic!("expected restricted bezier, got {:?}", y[0].easing);
        };
        let t0 = 0.01_f32;
        for step in 0..=20 {
            let p = step as f32 / 20.0;
            let original = easing_progress(LottieEase::B1, t0 + p * (1.0 - t0));
            let base = easing_progress(LottieEase::B1, t0);
            let expected = if 1.0 - base > 1e-6 {
                (original - base) / (1.0 - base)
            } else {
                p
            };
            let actual = {
                let u = solve_x(x1, x2, p);
                cubic_axis(u, y1, y2)
            };
            near(actual, expected, 2e-3);
        }
        // The end pose sits in the frame 189 hold, 0.05 frames before 190.
        near(plan.end.rotation, 0.0, 1e-4);
        near(plan.end.offset_x, (24.171 - 24.0) * 0.25, 1e-4);
        near(plan.end.offset_y, (23.923 - 24.0) * 0.25, 1e-4);
        // Rotation starts at 180 on the frame 175 hold and eases 175..185.
        assert!(key_near(&plan.rotation[0], 0.0, 180.0, 1e-4));
        assert_eq!(
            plan.rotation[0].easing,
            Some(Easing::Steps(1, StepPosition::JumpEnd))
        );
    }

    #[test]
    fn queue_one_queues_four_and_starts_the_oldest_when_full() {
        let a = ChevronState::NormalOff;
        let b = ChevronState::PointerOverOff;
        let c = ChevronState::PressedOff;
        let d = ChevronState::PointerOverOff;
        let e = ChevronState::PressedOff;
        let f = ChevronState::PointerOverOn;
        let mut machine = ChevronMachine::new(a);
        assert_eq!(machine.request(a), None, "same state is silent");
        let first = machine.request(b).unwrap();
        assert_eq!((first.from, first.to), (a, b));
        assert!(machine.running);
        assert_eq!(machine.request(c), None);
        assert_eq!(machine.request(d), None);
        assert_eq!(machine.request(e), None);
        assert_eq!(machine.request(f), None);
        assert_eq!(machine.pending.len(), QUEUE_LENGTH);
        // A fifth queued state starts the queue's front immediately.
        let g = ChevronState::NormalOff;
        let started = machine.request(g).unwrap();
        assert_eq!((started.from, started.to), (b, c));
        assert!(started.id > first.id);
        assert_eq!(machine.pending, [d, e, f, g]);
        // The replaced animation's completion is stale.
        assert_eq!(machine.finish(first.id), None);
        // The new animation completes and drains one queued state.
        let next = machine.finish(started.id).unwrap();
        assert_eq!((next.from, next.to), (c, d));
        assert_eq!(machine.pending, [e, f, g]);
        let next = machine.finish(next.id).unwrap();
        assert_eq!((next.from, next.to), (d, e));
        let next = machine.finish(next.id).unwrap();
        assert_eq!((next.from, next.to), (e, f));
        let next = machine.finish(next.id).unwrap();
        assert_eq!((next.from, next.to), (f, g));
        assert_eq!(machine.finish(next.id), None);
        assert!(!machine.running);
        assert!(machine.pending.is_empty());
        assert_eq!(machine.current, g);
    }

    #[test]
    fn state_for_swaps_the_meaning_of_on_and_off_for_up() {
        use ChevronState::*;
        assert_eq!(
            state_for(ExpandDirection::Down, false, Interaction::Normal),
            NormalOff
        );
        assert_eq!(
            state_for(ExpandDirection::Down, true, Interaction::Normal),
            NormalOn
        );
        assert_eq!(
            state_for(ExpandDirection::Down, false, Interaction::Hover),
            PointerOverOff
        );
        assert_eq!(
            state_for(ExpandDirection::Down, true, Interaction::Hover),
            PointerOverOn
        );
        assert_eq!(
            state_for(ExpandDirection::Down, false, Interaction::Pressed),
            PressedOff
        );
        assert_eq!(
            state_for(ExpandDirection::Down, true, Interaction::Pressed),
            PressedOn
        );
        assert_eq!(
            state_for(ExpandDirection::Down, false, Interaction::Disabled),
            NormalOff
        );
        assert_eq!(
            state_for(ExpandDirection::Down, true, Interaction::Disabled),
            NormalOn
        );
        assert_eq!(
            state_for(ExpandDirection::Up, false, Interaction::Normal),
            NormalOn
        );
        assert_eq!(
            state_for(ExpandDirection::Up, true, Interaction::Normal),
            NormalOff
        );
        assert_eq!(
            state_for(ExpandDirection::Up, false, Interaction::Hover),
            PointerOverOn
        );
        assert_eq!(
            state_for(ExpandDirection::Up, true, Interaction::Hover),
            PointerOverOff
        );
        assert_eq!(
            state_for(ExpandDirection::Up, false, Interaction::Pressed),
            PressedOn
        );
        assert_eq!(
            state_for(ExpandDirection::Up, true, Interaction::Pressed),
            PressedOff
        );
        assert_eq!(
            state_for(ExpandDirection::Up, false, Interaction::Disabled),
            NormalOn
        );
        assert_eq!(
            state_for(ExpandDirection::Up, true, Interaction::Disabled),
            NormalOff
        );
    }
}
