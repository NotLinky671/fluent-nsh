"""Counterexamples for the Border transition trajectory assertions."""

import unittest

from smoke_border import analyze_transition, project_onto

RED = (232, 17, 35)
BLUE = (0, 120, 212)
GREEN = (16, 124, 16)


def mix(start, end, progress):
    progress = min(1.0, max(0.0, progress))
    return tuple(round(start[i] + (end[i] - start[i]) * progress) for i in range(3))


def linear_trace(start, end, duration, *, step=25, curve=None):
    samples = [(0.0, start, 0.0)]
    for ms in range(step, duration, step):
        progress = ms / duration
        if curve is not None:
            progress = curve(progress)
        samples.append((float(ms), mix(start, end, progress), 0.0))
    samples.append((float(duration), end, 0.0))
    samples.append((float(duration + 20), end, 0.0))
    return samples


class TransitionAnalysisTests(unittest.TestCase):
    def assert_rejected(self, samples, start, end, expected_ms, *, require_linear=False, **kwargs):
        with self.assertRaises(AssertionError):
            analyze_transition(samples, start, end, expected_ms,
                               'counterexample', require_linear=require_linear, **kwargs)

    def test_linear_trace_passes(self):
        fitted = analyze_transition(linear_trace(RED, BLUE, 150), RED, BLUE, 150.0, 'linear')
        self.assertAlmostEqual(fitted, 150.0, delta=8.0)

    def test_wrong_direction_is_rejected(self):
        self.assert_rejected(linear_trace(BLUE, RED, 150), RED, BLUE, 150.0)

    def test_missing_intermediate_frames_are_rejected(self):
        samples = [(0.0, RED, 0.0), (20.0, BLUE, 0.0), (40.0, BLUE, 0.0)]
        self.assert_rejected(samples, RED, BLUE, 150.0)

    def test_wrong_duration_is_rejected(self):
        self.assert_rejected(linear_trace(RED, BLUE, 300), RED, BLUE, 150.0)

    def test_eased_trace_is_rejected_for_linear_transition(self):
        eased = linear_trace(RED, BLUE, 600, step=20,
                             curve=lambda p: 1.0 - (1.0 - p) ** 2)
        self.assert_rejected(eased, RED, BLUE, 600.0, require_linear=True)

    def test_non_monotonic_progress_is_rejected(self):
        samples = [(0.0, RED, 0.0)]
        for ms, progress in [(25, 0.2), (50, 0.6), (75, 0.4), (100, 0.8), (150, 1.0)]:
            samples.append((float(ms), mix(RED, BLUE, progress), 0.0))
        samples.append((170.0, BLUE, 0.0))
        self.assert_rejected(samples, RED, BLUE, 150.0)

    def test_off_line_intermediate_colour_is_rejected(self):
        samples = linear_trace(RED, BLUE, 150)
        samples[3] = (samples[3][0], GREEN, 0.0)
        self.assert_rejected(samples, RED, BLUE, 150.0)

    def test_wrong_final_colour_is_rejected(self):
        samples = linear_trace(RED, GREEN, 150)
        self.assert_rejected(samples, RED, BLUE, 150.0)

    def test_handoff_jumping_back_to_red_is_visible_in_projection(self):
        start = mix(RED, BLUE, 0.4)
        restarted_from_current = [mix(start, GREEN, p) for p in (0.0, 0.25, 0.5, 0.75, 1.0)]
        jumped_back = [mix(RED, GREEN, p) for p in (0.0, 0.5, 1.0)]
        self.assertGreater(
            min(max(abs(c[i] - start[i]) for i in range(3)) for c in restarted_from_current[1:]),
            0)
        self.assertLess(
            project_onto(jumped_back[1], start, GREEN)[0],
            0.5,
            'restarting from red must not look like progress from the on-screen colour')
        self.assertGreater(
            project_onto(restarted_from_current[2], start, GREEN)[0],
            0.4)


if __name__ == '__main__':
    unittest.main()
