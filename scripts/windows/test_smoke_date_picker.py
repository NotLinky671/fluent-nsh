"""Counterexamples for the DatePicker PickerFlyoutThemeTransition assertions."""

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
    # 15% band contraction with opacity held until 84 ms, then a linear fade.
    return [
        record(0, 0, 398, 255),
        record(50, 20, 350, 255),
        record(70, 50, 310, 200),
        record(90, 80, 270, 150),
        record(110, 110, 230, 100),
        record(130, 150, 210, 30),
        hidden(160),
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
        self.assertEqual(hide['last_height'], 60)
        self.assertEqual(hide['fade_ms'], 80.0)
        self.assertEqual(hide['motion_ms'], 130.0)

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

    def test_hide_clip_rising_fails(self):
        records = hide_trace()
        set_bounds(records[2], 10, 360)
        with self.assertRaisesRegex(AssertionError, 'clip height rose'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='rise')

    def test_hide_clip_moving_wrong_direction_fails(self):
        records = hide_trace()
        set_bounds(records[2], 10, 330)
        with self.assertRaisesRegex(AssertionError, 'clip top moved up'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='top')
        records = hide_trace()
        set_bounds(records[2], 50, 360)
        with self.assertRaisesRegex(AssertionError, 'clip bottom moved down'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='bottom')

    def test_hide_not_contracting_to_15_percent_fails(self):
        records = hide_trace()
        set_bounds(records[5], 125, 225)
        with self.assertRaisesRegex(AssertionError, 'closing clip did not contract'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='wide')

    def test_hide_opacity_rising_fails(self):
        records = hide_trace()
        records[3]['sample'] = [220, 220, 220]
        with self.assertRaisesRegex(AssertionError, 'opacity rose'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='opacity-rise')

    def test_hide_without_hold_fails(self):
        records = hide_trace()
        records[1]['sample'] = [240, 240, 240]
        with self.assertRaisesRegex(AssertionError, '84 ms hold'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='no-hold')

    def test_hide_without_intermediate_opacity_fails(self):
        records = hide_trace()
        for item, ms in zip(records[1:6], [60, 80, 100, 120, 140]):
            item['ms'] = ms
        records[-1]['ms'] = 170
        for item in records[2:4]:
            item['sample'] = [250, 250, 250]
        for item in records[4:6]:
            item['sample'] = [30, 30, 30]
        with self.assertRaisesRegex(AssertionError, 'no intermediate opacity frame'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='no-fade')

    def test_hide_fade_too_fast_fails(self):
        records = hide_trace()
        for item, ms in zip(records[:6], [0, 60, 70, 75, 80, 85]):
            item['ms'] = ms
        records[-1]['ms'] = 95
        records[2]['sample'] = [150, 150, 150]
        records[3]['sample'] = [50, 50, 50]
        records[4]['sample'] = [30, 30, 30]
        records[5]['sample'] = [20, 20, 20]
        with self.assertRaisesRegex(AssertionError, 'opacity fade took'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='fast-fade')

    def test_hide_vanishing_mid_fade_fails(self):
        records = hide_trace()
        records.insert(3, hidden(55))
        with self.assertRaisesRegex(AssertionError, 'vanished while closing'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='gap')

    def test_hide_window_blink_fails(self):
        records = hide_trace()
        records.insert(1, hidden(10))
        with self.assertRaisesRegex(AssertionError, 'vanished while closing'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='blink')

    def test_hide_staying_mounted_too_long_fails(self):
        records = hide_trace()
        records[-1]['ms'] = 500
        with self.assertRaisesRegex(AssertionError, 'popup stayed mounted'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='lingering')

    def test_hide_unmounting_without_fade_fails(self):
        records = [record(0, 0, 398, 255), hidden(30)]
        with self.assertRaisesRegex(AssertionError, 'too few intermediate clip heights'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='jump')

    def test_hide_without_unmount_fails(self):
        records = hide_trace()[:-1]
        with self.assertRaisesRegex(AssertionError, 'did not unmount'):
            self.check_hide(records, FULL_SAMPLE, FULL_HEIGHT, label='stuck')


if __name__ == '__main__':
    unittest.main()
