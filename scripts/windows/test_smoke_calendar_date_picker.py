"""Counterexamples for the CalendarDatePicker motion assertions."""

import sys
import unittest


def record(ms, top, sample=255):
    return {
        'ms': ms,
        'top': top,
        'left': None if top is None else 74,
        'right': None if top is None else 506,
        'bottom': None if top is None else 883,
        'sample': None if top is None else [sample, sample, sample],
    }


def hidden(ms):
    return record(ms, None, 0)


def show_trace(direction='down'):
    if direction == 'down':
        tops = [40, 43, 46, 48, 50, 52, 54, 55, 57]
    else:
        tops = [74, 70, 67, 64, 62, 60, 59, 58, 57]
    samples = [10, 80, 140, 200, 240, 255, 255, 255, 255]
    times = [100, 120, 140, 160, 180, 220, 260, 300, 500]
    return [hidden(0), hidden(60)] + [
        record(ms, top, sample) for ms, top, sample in zip(times, tops, samples)
    ]


def hide_trace():
    return [
        record(0, 57, 255),
        record(30, 57, 243),
        record(60, 57, 180),
        record(90, 57, 90),
        record(120, 57, 30),
        hidden(140),
    ]


@unittest.skipUnless(sys.platform == 'win32', 'Windows probe module')
class MotionAssertionTests(unittest.TestCase):
    def setUp(self):
        from smoke_calendar_date_picker import check_hide, check_show
        self.check_show = check_show
        self.check_hide = check_hide

    def test_valid_traces_pass(self):
        down = self.check_show(show_trace('down'), 255, 'down', label='down')
        up = self.check_show(show_trace('up'), 255, 'up', label='up')
        self.assertEqual(down['visible_travel_px'], 17)
        self.assertEqual(up['visible_travel_px'], 17)
        self.assertLess(down['first_top'], down['final_top'])
        self.assertGreater(up['first_top'], up['final_top'])
        hide = self.check_hide(hide_trace(), 255, label='hide')
        self.assertEqual(hide['top'], 57)
        self.assertEqual(hide['samples'], [255, 243, 180, 90, 30])
        self.assertEqual(hide['fade_ms'], 120.0)

    def test_wrong_slide_direction_fails(self):
        with self.assertRaisesRegex(AssertionError, 'upper starting position'):
            self.check_show(show_trace('up'), 255, 'down', label='wrong-down')
        with self.assertRaisesRegex(AssertionError, 'lower starting position'):
            self.check_show(show_trace('down'), 255, 'up', label='wrong-up')

    def test_backward_slide_motion_fails(self):
        records = show_trace('down')
        records[4]['top'], records[5]['top'] = records[5]['top'], records[4]['top']
        with self.assertRaisesRegex(AssertionError, 'moved backward'):
            self.check_show(records, 255, 'down', label='backward')

    def test_skipped_intermediate_positions_fail(self):
        records = [hidden(0), record(100, 50, 255), record(500, 57, 255)]
        with self.assertRaisesRegex(AssertionError, 'too few intermediate positions'):
            self.check_show(records, 255, 'down', label='jump')

    def test_missing_delay_fails(self):
        records = show_trace('down')
        records[1] = record(20, 40, 10)
        with self.assertRaisesRegex(AssertionError, 'first paint came only'):
            self.check_show(records, 255, 'down', label='no-delay')

    def test_skipped_fade_fails(self):
        records = [
            hidden(0),
            record(100, 40, 255),
            record(150, 45, 255),
            record(200, 50, 255),
            record(250, 55, 255),
            record(300, 57, 255),
        ]
        with self.assertRaisesRegex(AssertionError, 'opacity fade took'):
            self.check_show(records, 255, 'down', label='no-fade')

    def test_translation_moving_on_hide_fails(self):
        records = hide_trace()
        records[2]['top'] = 60
        with self.assertRaisesRegex(AssertionError, 'hide moved the popup'):
            self.check_hide(records, 255, label='hide-move')

    def test_hide_without_fade_fails(self):
        records = [record(0, 57, 255), record(20, 57, 255), hidden(30)]
        with self.assertRaisesRegex(AssertionError, 'no full frame before'):
            self.check_hide(records, 255, label='hide-jump')

    def test_hide_brightening_or_unmounting_mid_fade_fails(self):
        records = hide_trace()
        records[2]['sample'] = [250, 250, 250]
        with self.assertRaisesRegex(AssertionError, 'opacity rose'):
            self.check_hide(records, 255, label='hide-rise')
        gaps = hide_trace()
        gaps.insert(3, hidden(75))
        with self.assertRaisesRegex(AssertionError, 'vanished while closing'):
            self.check_hide(gaps, 255, label='hide-gap')

    def test_hide_window_blink_fails(self):
        records = hide_trace()
        records.insert(1, hidden(15))
        with self.assertRaisesRegex(AssertionError, 'vanished while closing'):
            self.check_hide(records, 255, label='hide-blink')


if __name__ == '__main__':
    unittest.main()
