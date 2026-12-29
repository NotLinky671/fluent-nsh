use super::*;

fn close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 1e-4,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn picker_transition_constants_match_winui_geometry() {
    close(OPEN_INITIAL_SCALE, 0.5);
    close(OPEN_FINAL_SCALE, 1.103_015_1);
    close(HOST_HEIGHT, 355.0);
    close(HIGHLIGHT_TOP, 157.5);
    close(FLYOUT_OFFSET, -194.5);
    close(OFFSET_FROM_CENTER, -20.5);
}

#[test]
fn picker_clip_matches_winui_opened_and_start_rects() {
    let open_start = PickerFrame::OPEN_START.clip();
    let open_end = PickerFrame::OPEN_END.clip();
    // At open start the clip is the 50% centered band of the 398 DIP flyout.
    close(open_start.offsets.top.0, 79.0);
    close(open_start.offsets.bottom.0, 120.0);
    // Open final expands about the field centre: 41 DIP clipped at the bottom.
    close(open_end.offsets.top.0, -41.0);
    close(open_end.offsets.bottom.0, 0.0);
}

#[test]
fn picker_open_motion_uses_split_ease_and_never_fades() {
    close(
        frame_at_open(OPEN_INITIAL_SCALE, 0.0, OFFSET_FROM_CENTER).scale,
        0.5,
    );
    let mid = frame_at_open(OPEN_INITIAL_SCALE, 125.0, OFFSET_FROM_CENTER);
    let expected = 0.5 + (OPEN_FINAL_SCALE - 0.5) * ease_split(0.5);
    close(mid.scale, expected);
    close(mid.opacity, 1.0);
    let end = frame_at_open(OPEN_INITIAL_SCALE, OPEN_MS, OFFSET_FROM_CENTER);
    assert_eq!(end, PickerFrame::OPEN_END);
    assert!(!end.clipped);
}

#[test]
fn clamped_picker_flyout_clips_around_the_field_centre() {
    // A flyout clamped back on screen has its field centre near the bottom:
    // OffsetFromCenter is positive, so open starts with a band at the bottom.
    let offset = 163.0;
    let start = PickerFrame::open_start(offset);
    close(start.scale, 0.819_095_5);
    let clip = start.clip();
    close(clip.offsets.top.0, 199.0);
    close(clip.offsets.bottom.0, -127.0);
    let end = PickerFrame::open_end(offset);
    close(end.scale, (0.5 + 163.0 / FLYOUT_HEIGHT) * 2.0);
    let clip = end.clip();
    close(clip.offsets.top.0, 0.0);
    close(clip.offsets.bottom.0, -326.0);
}

#[test]
fn picker_nav_icons_are_calendar_view_caret_svgs() {
    for glyph in ["caret_up", "caret_down"] {
        let expected = icon_variant(glyph, 12, IconStyle::Filled, None)
            .expect("bundled caret")
            .svg_markup()
            .expect("valid caret SVG");
        assert_eq!(selector_caret_markup(glyph), expected);
        assert!(expected.contains("viewBox=\"0 0 12 12\""));
    }
}
