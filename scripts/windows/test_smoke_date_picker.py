"""Counterexamples for the DatePicker open clip and immediate-close assertions."""

import sys
import unittest

FULL_HEIGHT = 398
FULL_SAMPLE = 255


def record(ms, top, bottom, sample=FULL_SAMPLE):
    return {
        'ms': ms,
        'top': top,
        'left': 12,
        'right': 312,
        'bottom': bottom,
        'height': None if top is None else bottom - top,
        'sample': None if top is None else [sample, sample, sample],
    }


def hidden(ms):
    return {
        'ms': ms,
        'top': None,
        'left': None,
        'right': None,
        'bottom': None,
        'height': None,
        'sample': None,
    }


def set_bounds(item, top, bottom):
    item['top'] = top
    item['bottom'] = bottom
    item['height'] = bottom - top


def show_trace():
    # 50% band growing from 199 DIP to the full 398 DIP over 250 ms.
    return [
        hidden(0),
        record(100, 100, 299),
        record(150, 80, 330),
        record(200, 60, 360),
        record(250, 40, 390),
        record(300, 30, 428),
    ]


def hide_trace():
    # Closing is immediate: the full opaque flyout unmounts on the next frame.
    return [
        record(0, 0, 398, 255),
        hidden(30),
    ]


@unittest.skipUnless(sys.platform == 'win32', 'Windows probe module')
class MotionAssertionTests(unittest.TestCase):
    def setUp(self):
        from smoke_date_picker import check_hide, check_show
        self.check_show = check_show
        self.check_hide = check_hide

    def test_valid_traces_pass(self):
        show = self.check_show(show_trace(), FULL_HEIGHT, label='show')
        self.assertEqual(show['first_height'], 199)
        self.assertEqual(show['final_height'], FULL_HEIGHT)
        self.assertEqual(show['motion_ms'], 200.0)
        hide = self.check_hide(hide_trace(), FULL_SAMPLE, FULL_HEIGHT, label='hide')
        self.assertEqual(hide['first_height'], FULL_HEIGHT)
        self.assertEqual(hide['last_height'], FULL_HEIGHT)
        self.assertEqual(hide['gone_ms'], 30)
        self.assertEqual(hide['visible_frames'], 1)

    def test_open_clip_moving_backward_fails(self):
        records = show_trace()
        set_bounds(records[2], 100, 250)
        with self.assertRaisesRegex(AssertionError, 'clip height moved backward'):
            self.check_show(records, FULL_HEIGHT, label='backward')

    def test_open_clip_top_moving_down_fails(self):
        records = show_trace()
        set_bounds(records[2], 110, 360)
        with self.assertRaisesRegex(AssertionError, 'clip top moved down'):
            self.check_show(records, FULL_HEIGHT, label='top-down')

    def test_open_clip_bottom_moving_up_fails(self):
        records = [
            hidden(0),
            record(100, 100, 299),
            record(150, 80, 330),
            record(200, 20, 280),
            record(300, 0, 398),
        ]
        with self.assertRaisesRegex(AssertionError, 'clip bottom moved up'):
            self.check_show(records, FULL_HEIGHT, label='bottom-up')

    def test_open_fade_instead_of_clip_fails(self):
        records = show_trace()
        records[1]['sample'] = [200, 200, 200]
        with self.assertRaisesRegex(AssertionError, 'opening faded instead of clipping'):
            self.check_show(records, FULL_HEIGHT, label='fade')

    def test_open_without_intermediate_heights_fails(self):
        records = [hidden(0), record(100, 100, 299), record(300, 0, 398)]
        with self.assertRaisesRegex(AssertionError, 'too few intermediate clip heights'):
            self.check_show(records, FULL_HEIGHT, label='jump')

    def test_open_not_starting_closed_fails(self):
        records = [
            hidden(0),
            record(100, 50, 350),
            record(150, 40, 370),
            record(200, 30, 390),
            record(300, 30, 428),
        ]
        with self.assertRaisesRegex(AssertionError, 'expected a 50% starting clip'):
            self.check_show(records, FULL_HEIGHT, label='too-wide')

    def test_open_not_reaching_full_height_fails(self):
        records = show_trace()
        set_bounds(records[-1], 20, 390)
        with self.assertRaisesRegex(AssertionError, 'final height'):
            self.check_show(records, FULL_HEIGHT, label='short')

    def test_open_motion_too_fast_or_too_slow_fails(self):
        fast = show_trace()
        for item in fast[1:]:
            item['ms'] = 100 + (item['ms'] - 100) / 10
        with self.assertRaisesRegex(AssertionError, 'clip transition took'):
            self.check_show(fast, FULL_HEIGHT, label='fast')
        slow = show_trace()
        for item in slow[1:]:
            item['ms'] = 100 + (item['ms'] - 100) * 3
        with self.assertRaisesRegex(AssertionError, 'clip transition took'):
            self.check_show(slow, FULL_HEIGHT, label='slow')

    def test_hide_clip_contraction_fails(self):
        records = [record(0, 0, 398, 255), record(40, 20, 360, 255), hidden(80)]
        with self.assertRaisesRegex(AssertionError, 'closing animated the clip height'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='contract')

    def test_hide_fade_fails(self):
        records = [record(0, 0, 398, 255), record(40, 0, 398, 180), hidden(80)]
        with self.assertRaisesRegex(AssertionError, 'closing faded the flyout'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='fade')

    def test_hide_without_unmount_fails(self):
        records = [record(0, 0, 398, 255), record(50, 0, 398, 255)]
        with self.assertRaisesRegex(AssertionError, 'did not unmount after closing'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='stuck')

    def test_hide_staying_mounted_too_long_fails(self):
        records = [record(0, 0, 398, 255), hidden(400)]
        with self.assertRaisesRegex(AssertionError, 'stayed mounted'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='lingering')

    def test_hide_without_any_visible_frame_fails(self):
        with self.assertRaisesRegex(AssertionError, 'never painted before closing'):
            self.check_hide([hidden(0)], FULL_SAMPLE, FULL_HEIGHT, label='empty')


@unittest.skipUnless(sys.platform == 'win32', 'Windows probe module')
class WrapAssertionTests(unittest.TestCase):
    def setUp(self):
        from smoke_date_picker import check_month_step_trace
        self.check_month_step_trace = check_month_step_trace

    def trace(self):
        return {
            'expected': ['January', '31', '2026'],
            'settled_y': 323.5,
            'stray_gray_px': 0,
            'frames': [(0.0, 60), (20.0, 42), (40.0, 28), (60.0, 16), (80.0, 8), (100.0, 2), (140.0, 0)],
        }

    def test_valid_wrap_trace_passes(self):
        checked = self.check_month_step_trace(self.trace(), 60.0)
        self.assertEqual(checked['peak_px'], 60)
        self.assertEqual(checked['moving_frames'], 5)

    def test_travelling_grey_row_fails(self):
        trace = self.trace()
        trace['stray_gray_px'] = 34
        with self.assertRaisesRegex(AssertionError, 'grey row fill visible during scroll'):
            self.check_month_step_trace(trace, 60.0)

    def test_jump_without_motion_fails(self):
        trace = self.trace()
        trace['frames'] = [(0.0, 0), (20.0, 0), (40.0, 0)]
        with self.assertRaisesRegex(AssertionError, 'jumped instead of animating'):
            self.check_month_step_trace(trace, 60.0)


if __name__ == '__main__':
    unittest.main()
