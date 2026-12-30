"""Directional counterexamples for the Expander probe's trajectory checks."""

import unittest

import smoke_expander as probe


def crop(height, width, *, red=lambda x, y: 0):
    data = bytearray()
    for y in range(height):
        for x in range(width):
            value = red(x, y)
            data.extend((0, 0, value, 255))
    return height, width, bytes(data)


def progress_samples(curve, duration_ms, offset_ms, times, *, reverse=False):
    samples = []
    for elapsed in times:
        t = min(1.0, max(0.0, (elapsed - offset_ms) / duration_ms))
        value = probe.bezier_ease(*curve, t)
        samples.append((elapsed, 1.0 - value if reverse else value))
    return samples


TIMES = [0, 25, 40, 55, 70, 90, 115, 140, 170, 210, 260, 330, 420, 500, 560]


class SlideAnalysisTests(unittest.TestCase):
    curves = [
        (probe.EXPAND_CURVE, probe.EXPAND_MS, 4),
        (probe.COLLAPSE_CURVE, probe.COLLAPSE_MS, 3),
    ]

    def test_valid_expand_and_collapse_trajectories_pass(self):
        for curve, duration, count in self.curves:
            samples = progress_samples(curve, duration, 20, TIMES)
            summary = probe.analyze_slide('valid', samples, curve, duration, count)
            self.assertEqual(summary['offset_ms'], 20.0)
            self.assertLessEqual(summary['rms'], 0.001)
            self.assertGreaterEqual(summary['intermediate_frames'], count)

    def test_wrong_direction_fails(self):
        curve, duration, count = self.curves[0]
        samples = progress_samples(curve, duration, 20, TIMES, reverse=True)
        with self.assertRaisesRegex(AssertionError, 'non-monotonic|curve|RMS'):
            probe.analyze_slide('backwards', samples, curve, duration, count)

    def test_no_intermediate_frames_fails(self):
        curve, duration, count = self.curves[0]
        samples = [(0, 0.0), (20, 0.0), (360, 1.0), (400, 1.0), (450, 1.0), (500, 1.0)]
        with self.assertRaisesRegex(AssertionError, 'could not fit|intermediate|RMS'):
            probe.analyze_slide('teleport', samples, curve, duration, count)

    def test_wrong_curve_fails(self):
        curve, duration, count = self.curves[1]
        linear = progress_samples((0.333, 0.333, 0.667, 0.667), duration, 20, TIMES)
        with self.assertRaisesRegex(AssertionError, 'RMS|curve'):
            probe.analyze_slide('linear', linear, curve, duration, count)

    def test_late_start_fails(self):
        curve, duration, count = self.curves[0]
        late = progress_samples(curve, duration, 180, [x + 160 for x in TIMES])
        with self.assertRaisesRegex(AssertionError, 'offset'):
            probe.analyze_slide('late', late, curve, duration, count)


class ChevronAnalysisTests(unittest.TestCase):
    width = height = 8

    def start(self):
        return crop(self.height, self.width, red=lambda x, y: 255 if y < 4 else 0)

    def end(self):
        return crop(self.height, self.width, red=lambda x, y: 255 if y >= 4 else 0)

    def middle(self):
        return crop(self.height, self.width, red=lambda x, y: 255 if x < 4 else 0)

    def test_delayed_flip_passes(self):
        frames = [(0, self.start()), (120, self.start()), (250, self.middle()),
                  (340, self.middle()), (430, self.end()), (500, self.end())]
        summary = probe.analyze_chevron('valid', frames, self.start())
        self.assertEqual(summary['first_change_ms'], 250)
        self.assertEqual(summary['settled_ms'], 430)

    def test_early_rotation_fails(self):
        frames = [(0, self.start()), (60, self.middle()), (300, self.middle()),
                  (430, self.end())]
        with self.assertRaisesRegex(AssertionError, 'before its ~250ms hold'):
            probe.analyze_chevron('early', frames, self.start())

    def test_missing_intermediate_pose_fails(self):
        frames = [(0, self.start()), (250, self.start()), (380, self.end()), (500, self.end())]
        with self.assertRaisesRegex(AssertionError, 'too short'):
            probe.analyze_chevron('jump', frames, self.start())

    def test_wrong_direction_fails(self):
        frames = [(0, self.start()), (250, self.middle()), (430, self.end()),
                  (500, self.start())]
        with self.assertRaisesRegex(AssertionError, 'did not settle'):
            probe.analyze_chevron('reversed', frames, self.start())


if __name__ == '__main__':
    unittest.main()
