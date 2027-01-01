"""Counterexamples for the SplitView trajectory and pixel assertions."""

import unittest

from smoke_split_view import (
    BLUE, COMPACT_LENGTH, CONTRAST, DARK, GREEN, INLINE_CLOSE_MS, INLINE_CURVE,
    INLINE_OPEN_MS, LIGHT, OPEN_LENGTH, OVERLAY_CLOSE_MS, OVERLAY_CURVE,
    OVERLAY_OPEN_MS, RED, assert_reduced, cubic_bezier, fit_tween, is_ink, near,
    rightmost_ink, row_extent, texts_inside,
)


def trace(start, end, duration_ms, curve, *, latency=40.0, step=16.7, settle=150.0,
          stop_at=None, jitter_ms=0.0):
    """A trajectory sampled every `step` ms, starting at `latency` ms.

    `jitter_ms` shifts each sampled frame's timestamp by -jitter, 0 or +jitter
    in turn, the way a frame clock and the capture loop disagree in practice.
    """
    samples = []
    ms = 0.0
    while ms < latency:
        samples.append((round(ms, 1), start))
        ms += step
    index = 0
    while True:
        t = (ms - latency) / duration_ms
        if stop_at is not None and t >= stop_at:
            t = stop_at
        wobble = (index % 3 - 1) * jitter_ms if jitter_ms else 0.0
        effective = min(1.0, max(0.0, (ms + wobble - latency) / duration_ms))
        if stop_at is not None:
            effective = min(effective, stop_at)
        value = start + (end - start) * cubic_bezier(curve, effective)
        samples.append((round(ms, 1), round(value, 3)))
        index += 1
        if t >= 1.0 and ms > latency + duration_ms + settle:
            break
        if stop_at is not None and t >= stop_at:
            break
        ms += step
    return samples


def raw_row(*colors):
    return b''.join(bytes(color) for color in colors)


class TrajectoryTests(unittest.TestCase):
    def fit(self, samples, start, end, duration_ms, curve, **options):
        return fit_tween(samples, start, end, duration_ms, curve, label='counterexample', **options)

    def test_overlay_open_trace_passes(self):
        fitted = self.fit(trace(0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE, latency=52),
                          0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)
        self.assertLessEqual(fitted['error'], 0.01)
        self.assertAlmostEqual(fitted['duration'], OVERLAY_OPEN_MS, delta=20.0)
        self.assertEqual(fitted['latency'], 52)

    def test_overlay_close_trace_passes(self):
        fitted = self.fit(trace(OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE, latency=30),
                          OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE)
        self.assertLessEqual(fitted['error'], 0.01)
        self.assertAlmostEqual(fitted['duration'], OVERLAY_CLOSE_MS, delta=OVERLAY_CLOSE_MS * 0.4)

    def test_inline_open_and_close_traces_pass(self):
        opened = self.fit(trace(0.0, OPEN_LENGTH, INLINE_OPEN_MS, INLINE_CURVE, latency=48),
                          0.0, OPEN_LENGTH, INLINE_OPEN_MS, INLINE_CURVE, min_mid=3)
        self.assertLessEqual(opened['error'], 0.01)
        closed = self.fit(trace(OPEN_LENGTH, 0.0, INLINE_CLOSE_MS, INLINE_CURVE, latency=40),
                          OPEN_LENGTH, 0.0, INLINE_CLOSE_MS, INLINE_CURVE)
        self.assertLessEqual(closed['error'], 0.01)
        self.assertAlmostEqual(closed['duration'], INLINE_CLOSE_MS, delta=10.0)

    def test_compact_inline_left_close_trace_passes(self):
        fitted = self.fit(trace(OPEN_LENGTH, COMPACT_LENGTH, INLINE_OPEN_MS, INLINE_CURVE, latency=44),
                          OPEN_LENGTH, COMPACT_LENGTH, INLINE_OPEN_MS, INLINE_CURVE, min_mid=3)
        self.assertLessEqual(fitted['error'], 0.01)

    def test_compact_inline_right_close_trace_passes(self):
        # The official OpenInlineRight -> ClosedCompactRight storyboard uses
        # SplitViewPaneAnimationCloseDuration (0.1 s).
        fitted = self.fit(trace(OPEN_LENGTH, COMPACT_LENGTH, INLINE_CLOSE_MS, INLINE_CURVE, latency=24),
                          OPEN_LENGTH, COMPACT_LENGTH, INLINE_CLOSE_MS, INLINE_CURVE, min_mid=1)
        self.assertLessEqual(fitted['error'], 0.01)

    def test_jittered_trace_still_passes_at_the_storyboard_duration(self):
        samples = trace(0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE, latency=56,
                        step=16.0, jitter_ms=5.0)
        fitted = self.fit(samples, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)
        self.assertLessEqual(fitted['error'], 0.14)
        self.assertLessEqual(abs(fitted['duration'] - OVERLAY_OPEN_MS), OVERLAY_OPEN_MS * 0.4)

    def test_noisy_close_trace_still_passes(self):
        # Real 120 ms closes show up to ~6 ms of frame-timing jitter.
        samples = trace(OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE, latency=28,
                        step=16.7, jitter_ms=6.0)
        fitted = self.fit(samples, OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE, min_mid=1)
        self.assertLessEqual(fitted['error'], 0.14)
        self.assertLessEqual(abs(fitted['duration'] - OVERLAY_CLOSE_MS), 60.0)

    def test_linear_trace_is_rejected(self):
        samples = [(ms, min(OPEN_LENGTH, OPEN_LENGTH * max(0.0, (ms - 40) / 350)))
                   for ms in [0, 20, 40, 60, 80, 100, 130, 160, 200, 250, 300, 350, 400, 600]]
        with self.assertRaisesRegex(AssertionError, 'not the 350 ms curve'):
            self.fit(samples, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)

    def test_inline_curve_is_not_the_overlay_curve(self):
        # The two KeySplines differ by up to 0.137 in progress at the same
        # duration; the fitted duration is what separates them.
        samples = trace(0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, INLINE_CURVE, latency=40)
        with self.assertRaisesRegex(AssertionError, 'not the 350 ms curve|fitted duration'):
            self.fit(samples, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)

    def test_longer_duration_is_rejected(self):
        samples = trace(0.0, OPEN_LENGTH, 1000.0, OVERLAY_CURVE, latency=40, settle=350.0)
        with self.assertRaisesRegex(AssertionError, 'not the 350 ms curve|fitted duration'):
            self.fit(samples, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)

    def test_stretched_trace_is_rejected_by_the_fitted_duration(self):
        samples = trace(0.0, OPEN_LENGTH, 520.0, OVERLAY_CURVE, latency=40, settle=200.0)
        with self.assertRaisesRegex(AssertionError, 'fitted duration'):
            self.fit(samples, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)

    def test_slower_close_is_rejected(self):
        samples = trace(OPEN_LENGTH, 0.0, 300.0, OVERLAY_CURVE, latency=30, settle=250.0)
        with self.assertRaisesRegex(AssertionError, 'not the 120 ms curve'):
            self.fit(samples, OPEN_LENGTH, 0.0, OVERLAY_CLOSE_MS, OVERLAY_CURVE, min_mid=1)

    def test_reverse_trace_is_rejected(self):
        samples = trace(OPEN_LENGTH, 0.0, OVERLAY_OPEN_MS, OVERLAY_CURVE)
        with self.assertRaisesRegex(AssertionError, 'did not settle'):
            self.fit(samples, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)

    def test_opposite_movement_is_rejected(self):
        samples = [(0.0, 0.0), (40.0, 0.0), (80.0, -40.0), (120.0, -80.0), (200.0, -80.0)]
        with self.assertRaisesRegex(AssertionError, 'moved opposite the direction'):
            self.fit(samples, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)

    def test_never_settling_is_rejected(self):
        samples = trace(0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE, stop_at=0.7)
        with self.assertRaisesRegex(AssertionError, 'did not settle'):
            self.fit(samples, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)

    def test_skipped_animation_is_rejected(self):
        samples = [(0.0, 0.0), (20.0, 0.0), (40.0, OPEN_LENGTH), (60.0, OPEN_LENGTH), (200.0, OPEN_LENGTH)]
        with self.assertRaisesRegex(AssertionError, 'too few intermediate frames'):
            self.fit(samples, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)

    def test_single_intermediate_frame_is_rejected(self):
        samples = [(0.0, 0.0), (100.0, 0.0), (250.0, 160.0), (600.0, OPEN_LENGTH), (700.0, OPEN_LENGTH)]
        with self.assertRaisesRegex(AssertionError, 'too few intermediate frames'):
            self.fit(samples, 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)

    def test_no_samples_is_rejected(self):
        with self.assertRaisesRegex(AssertionError, 'no samples'):
            self.fit([], 0.0, OPEN_LENGTH, OVERLAY_OPEN_MS, OVERLAY_CURVE)

    def test_reduced_trace_with_only_settled_poses_passes(self):
        assert_reduced([(0.0, 0.0), (12.0, 0.0), (30.0, OPEN_LENGTH), (60.0, OPEN_LENGTH)],
                       0.0, OPEN_LENGTH, label='reduced')
        assert_reduced([(0.0, OPEN_LENGTH), (10.0, OPEN_LENGTH), (25.0, 0.0), (80.0, 0.0)],
                       OPEN_LENGTH, 0.0, label='reduced')

    def test_reduced_trace_with_an_intermediate_pose_is_rejected(self):
        with self.assertRaisesRegex(AssertionError, 'intermediate pose'):
            assert_reduced([(0.0, 0.0), (10.0, 100.0), (30.0, OPEN_LENGTH)], 0.0, OPEN_LENGTH, label='reduced')

    def test_reduced_trace_that_never_settles_is_rejected(self):
        with self.assertRaisesRegex(AssertionError, 'never reached'):
            assert_reduced([(0.0, 0.0), (10.0, 0.0), (30.0, 0.0)], 0.0, OPEN_LENGTH, label='reduced')


class PixelTests(unittest.TestCase):
    PANE = RED
    CONTENT = LIGHT['canvas']

    def test_row_extent_counts_from_either_side(self):
        row = raw_row(self.CONTENT, self.PANE, self.PANE, self.CONTENT, self.CONTENT)
        self.assertEqual(row_extent(row, self.PANE), 0)
        row = raw_row(self.PANE, self.PANE, self.CONTENT, self.CONTENT)
        self.assertEqual(row_extent(row, self.PANE), 2)
        self.assertEqual(row_extent(row, self.PANE, 'right'), 0)
        row = raw_row(self.CONTENT, self.PANE, self.PANE)
        self.assertEqual(row_extent(row, self.PANE, 'right'), 2)
        row = raw_row(self.PANE, self.PANE, self.PANE)
        self.assertEqual(row_extent(row, self.PANE), 3)
        self.assertEqual(row_extent(row, self.PANE, 'right'), 3)

    def test_row_extent_tolerates_small_colour_drift(self):
        drifted = (255, 4, 4)
        self.assertEqual(row_extent(raw_row(drifted, self.CONTENT), self.PANE), 1)
        far = (255, 20, 20)
        self.assertEqual(row_extent(raw_row(far, self.CONTENT), self.PANE), 0)

    def test_default_pane_and_canvas_are_one_unit_apart(self):
        # The light theme's #F2F2F2 rail and #F3F3F3 content must be compared
        # with tolerance 0; the looser colour tolerance cannot tell them apart.
        self.assertEqual(LIGHT['pane'], (242, 242, 242))
        self.assertEqual(LIGHT['canvas'], (243, 243, 243))
        self.assertFalse(near(LIGHT['pane'], LIGHT['canvas'], 0))
        self.assertTrue(near(LIGHT['pane'], LIGHT['canvas'], 1))

    def test_theme_surfaces_match_the_showcase(self):
        self.assertEqual(LIGHT['options'], (251, 251, 251))
        self.assertEqual(LIGHT['divider'], (229, 229, 229))
        self.assertEqual(DARK['canvas'], (32, 32, 32))
        self.assertEqual(DARK['pane'], (23, 23, 23))
        self.assertEqual(DARK['options'], (43, 43, 43))
        self.assertEqual(DARK['divider'], (58, 58, 58))
        self.assertEqual(CONTRAST['canvas'], (0, 0, 0))
        self.assertEqual(CONTRAST['divider'], (255, 255, 255))
        self.assertEqual(CONTRAST['border'], (255, 255, 255))

    def test_is_ink_uses_theme_polarity_and_rejects_pane_colours(self):
        dark_ink = LIGHT['ink']
        self.assertTrue(is_ink((0, 0, 0), dark_ink))
        self.assertTrue(is_ink((90, 90, 90), dark_ink))
        self.assertFalse(is_ink((243, 243, 243), dark_ink))
        self.assertFalse(is_ink(RED, dark_ink))
        self.assertFalse(is_ink(BLUE, dark_ink))
        self.assertFalse(is_ink(GREEN, dark_ink))
        bright_ink = DARK['ink']
        self.assertTrue(is_ink((255, 255, 255), bright_ink))
        self.assertTrue(is_ink((180, 180, 180), bright_ink))
        self.assertFalse(is_ink((170, 170, 170), bright_ink))
        self.assertFalse(is_ink((32, 32, 32), bright_ink))
        self.assertFalse(is_ink(RED, bright_ink))
        self.assertFalse(is_ink(BLUE, bright_ink))
        self.assertFalse(is_ink(GREEN, bright_ink))

    def test_rightmost_ink_returns_the_last_ink_pixel(self):
        ink = LIGHT['ink']
        row = raw_row(self.CONTENT, ink, self.CONTENT, ink, self.CONTENT)
        self.assertEqual(rightmost_ink(row, ink), 3)
        self.assertIsNone(rightmost_ink(raw_row(self.CONTENT, self.CONTENT), ink))

    def test_texts_inside_keeps_only_the_selected_value(self):
        bounds = (100, 100, 200, 40)
        nodes = [
            {'role': 'ControlType.Text', 'name': 'Header', 'bounds': (100, 70, 200, 24)},
            {'role': 'ControlType.Text', 'name': 'Value', 'bounds': (110, 108, 120, 20)},
            {'role': 'ControlType.Text', 'name': 'Overflow', 'bounds': (110, 108, 240, 20)},
            {'role': 'ControlType.Button', 'name': 'Other', 'bounds': (110, 108, 20, 20)},
        ]
        self.assertEqual([n['name'] for n in texts_inside(nodes, bounds)], ['Value'])

    def test_cubic_bezier_matches_winui_key_splines(self):
        self.assertEqual(cubic_bezier(OVERLAY_CURVE, 0.0), 0.0)
        self.assertAlmostEqual(cubic_bezier(OVERLAY_CURVE, 1.0), 1.0, places=6)
        self.assertAlmostEqual(cubic_bezier(OVERLAY_CURVE, 0.05), 0.369, delta=0.002)
        self.assertAlmostEqual(cubic_bezier(OVERLAY_CURVE, 0.2), 0.794, delta=0.002)
        self.assertAlmostEqual(cubic_bezier(OVERLAY_CURVE, 0.5), 0.966, delta=0.002)
        self.assertAlmostEqual(cubic_bezier(INLINE_CURVE, 0.05), 0.353, delta=0.002)
        self.assertAlmostEqual(cubic_bezier(INLINE_CURVE, 0.2), 0.657, delta=0.002)
        self.assertAlmostEqual(cubic_bezier(INLINE_CURVE, 0.5), 0.900, delta=0.002)
        self.assertEqual(cubic_bezier(OVERLAY_CURVE, -1.0), 0.0)
        self.assertAlmostEqual(cubic_bezier(OVERLAY_CURVE, 2.0), 1.0, places=6)

    def test_near_compares_every_channel(self):
        self.assertTrue(near((10, 20, 30), (14, 16, 25), 6))
        self.assertFalse(near((10, 20, 30), (17, 20, 30), 6))


if __name__ == '__main__':
    unittest.main()
