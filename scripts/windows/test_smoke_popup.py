"""Counterexamples for the Popup show/hide and overlay assertions."""

import sys
import unittest

BASELINE = 243
FULL = 255
TOP = 168
LEFT = 200


def frame(ms, sample, top=TOP, bg=None, left=LEFT):
    record = {'ms': ms, 'top': None if sample is None else top,
              'left': None if sample is None or top is None else left,
              'sample': None if sample is None else sample}
    if bg is not None:
        record['bg'] = bg
    return record


def hidden(ms, bg=None):
    record = {'ms': ms, 'top': None, 'left': None, 'sample': BASELINE}
    if bg is not None:
        record['bg'] = bg
    return record


def fade_show():
    return [
        hidden(0),
        hidden(20),
        frame(90, 245),
        frame(100, 249),
        frame(110, 252),
        frame(130, 255),
        frame(300, 255),
    ]


def slide_show(direction='down'):
    if direction == 'down':
        tops = [190, 198, 205, 210, 212, 214, 215, 216]
    else:
        tops = [220, 214, 210, 207, 204, 202, 201, 200]
    samples = [245, 250, 252, 255, 255, 255, 255, 255]
    times = [100, 115, 130, 145, 160, 180, 210, 230]
    records = [hidden(0), hidden(30)]
    for ms, top, sample in zip(times, tops, samples):
        records.append(frame(ms, sample, top))
    records.append(frame(400, 255, tops[-1]))
    return records


def slide_show_x(direction='right'):
    if direction == 'right':
        lefts = [170, 178, 185, 190, 193, 195, 197, 198]
    else:
        lefts = [230, 224, 218, 213, 209, 206, 203, 200]
    samples = [245, 250, 252, 255, 255, 255, 255, 255]
    times = [100, 115, 130, 145, 160, 180, 210, 230]
    records = [hidden(0), hidden(30)]
    for ms, left, sample in zip(times, lefts, samples):
        records.append(frame(ms, sample, left=left))
    records.append(frame(400, 255, left=lefts[-1]))
    return records


def hide_trace():
    return [
        frame(0, 255),
        frame(50, 255),
        frame(60, 252),
        frame(75, 248, 169),
        frame(90, 245, 169),
        frame(110, 243, None),
        frame(140, 243, None),
    ]


def overlay_show():
    return [
        {'ms': 0, 'top': None, 'sample': 243, 'bg': 243},
        {'ms': 30, 'top': None, 'sample': 243, 'bg': 243},
        {'ms': 90, 'top': None, 'sample': 238, 'bg': 238},
        {'ms': 100, 'top': None, 'sample': 234, 'bg': 225},
        {'ms': 115, 'top': None, 'sample': 238, 'bg': 200},
        {'ms': 130, 'top': None, 'sample': 248, 'bg': 175},
        {'ms': 140, 'top': None, 'sample': 253, 'bg': 170},
        {'ms': 150, 'top': None, 'sample': 255, 'bg': 170},
        {'ms': 300, 'top': None, 'sample': 255, 'bg': 170},
    ]


def overlay_hide():
    return [
        {'ms': 0, 'top': 168, 'sample': 255, 'bg': 170},
        {'ms': 50, 'top': 168, 'sample': 255, 'bg': 243},
        {'ms': 70, 'top': 168, 'sample': 252, 'bg': 243},
        {'ms': 85, 'top': 169, 'sample': 248, 'bg': 243},
        {'ms': 100, 'top': 168, 'sample': 245, 'bg': 243},
        {'ms': 115, 'top': None, 'sample': 243, 'bg': 243},
        {'ms': 140, 'top': None, 'sample': 243, 'bg': 243},
    ]


@unittest.skipUnless(sys.platform == 'win32', 'Windows probe module')
class MotionAssertionTests(unittest.TestCase):
    def setUp(self):
        from smoke_popup import check_hide, check_instant_hide, check_instant_show, check_show
        self.check_show = check_show
        self.check_hide = check_hide
        self.check_instant_show = check_instant_show
        self.check_instant_hide = check_instant_hide

    def test_valid_traces_pass(self):
        summary = self.check_show(fade_show(), BASELINE, FULL, direction=None, label='fade')
        self.assertEqual(summary['fade_ms'], 40.0)
        self.assertEqual(summary['final_top'], TOP)
        down = self.check_show(slide_show('down'), BASELINE, FULL, direction='down',
                               label='down')
        self.assertEqual(down['visible_travel_px'], 26)
        up = self.check_show(slide_show('up'), BASELINE, FULL, direction='up', label='up')
        self.assertEqual(up['visible_travel_px'], 20)
        right = self.check_show(slide_show_x('right'), BASELINE, FULL, direction='right',
                                label='right')
        self.assertEqual(right['visible_travel_px'], 28)
        left = self.check_show(slide_show_x('left'), BASELINE, FULL, direction='left',
                               label='left')
        self.assertEqual(left['visible_travel_px'], 30)
        hide = self.check_hide(hide_trace(), BASELINE, FULL, label='hide')
        self.assertEqual(hide['fade_ms'], 40.0)
        self.assertEqual(hide['gone_ms'], 110)

    def test_fade_moving_fails(self):
        records = fade_show()
        records[3]['top'] = 150
        with self.assertRaisesRegex(AssertionError, 'fade moved the popup'):
            self.check_show(records, BASELINE, FULL, direction=None, label='move')

    def test_fade_without_delay_fails(self):
        records = [
            hidden(0),
            frame(20, 245),
            frame(30, 249),
            frame(40, 252),
            frame(60, 255),
            frame(200, 255),
        ]
        with self.assertRaisesRegex(AssertionError, 'first paint came only'):
            self.check_show(records, BASELINE, FULL, direction=None, label='early')

    def test_fade_too_fast_or_slow_fails(self):
        fast = fade_show()
        for record in fast[2:]:
            record['ms'] = 90 + (record['ms'] - 90) / 4
        with self.assertRaisesRegex(AssertionError, 'opacity fade took'):
            self.check_show(fast, BASELINE, FULL, direction=None, label='fast')
        slow = fade_show()
        for record in slow[2:]:
            record['ms'] = 90 + (record['ms'] - 90) * 8
        with self.assertRaisesRegex(AssertionError, 'opacity fade took'):
            self.check_show(slow, BASELINE, FULL, direction=None, label='slow')

    def test_fade_without_intermediate_samples_fails(self):
        records = [hidden(0), hidden(20), frame(90, 245), frame(130, 255), frame(300, 255)]
        with self.assertRaisesRegex(AssertionError, 'too few intermediate opacity samples'):
            self.check_show(records, BASELINE, FULL, direction=None, label='jump')

    def test_slide_wrong_direction_fails(self):
        records = slide_show('down')
        records[2]['top'] = 216
        with self.assertRaisesRegex(AssertionError, 'expected an upper starting position'):
            self.check_show(records, BASELINE, FULL, direction='down', label='wrong')
        records = slide_show('up')
        records[2]['top'] = 200
        with self.assertRaisesRegex(AssertionError, 'expected a lower starting position'):
            self.check_show(records, BASELINE, FULL, direction='up', label='wrong-up')

    def test_slide_moving_backward_fails(self):
        records = slide_show('down')
        records[4]['top'] = 195
        with self.assertRaisesRegex(AssertionError, 'top moved backward'):
            self.check_show(records, BASELINE, FULL, direction='down', label='back')

    def test_horizontal_slide_wrong_direction_fails(self):
        records = slide_show_x('right')
        records[2]['left'] = 198
        with self.assertRaisesRegex(AssertionError, 'expected a left-side starting position'):
            self.check_show(records, BASELINE, FULL, direction='right', label='wrong-right')
        records = slide_show_x('left')
        records[2]['left'] = 200
        with self.assertRaisesRegex(AssertionError, 'expected a right-side starting position'):
            self.check_show(records, BASELINE, FULL, direction='left', label='wrong-left')

    def test_horizontal_slide_moving_backward_fails(self):
        records = slide_show_x('right')
        records[4]['left'] = 175
        with self.assertRaisesRegex(AssertionError, 'left moved backward'):
            self.check_show(records, BASELINE, FULL, direction='right', label='back-x')

    def test_slide_moving_sideways_fails(self):
        records = slide_show('down')
        records[4]['left'] = LEFT + 6
        with self.assertRaisesRegex(AssertionError, 'slide moved horizontally'):
            self.check_show(records, BASELINE, FULL, direction='down', label='sideways')
        records = slide_show_x('right')
        records[4]['top'] = TOP + 6
        with self.assertRaisesRegex(AssertionError, 'slide moved vertically'):
            self.check_show(records, BASELINE, FULL, direction='right', label='sideways-x')

    def test_slide_without_intermediate_positions_fails(self):
        records = [hidden(0), hidden(30), frame(100, 245, 190), frame(130, 252, 216),
                   frame(145, 255, 216), frame(400, 255, 216)]
        with self.assertRaisesRegex(AssertionError, 'too few intermediate positions'):
            self.check_show(records, BASELINE, FULL, direction='down', label='jump')

    def test_slide_stopping_before_fade_finishes_fails(self):
        records = [
            hidden(0), hidden(30),
            frame(100, 245, 190), frame(120, 250, 200), frame(140, 252, 215),
            frame(200, 255, 216), frame(400, 255, 216),
        ]
        with self.assertRaisesRegex(AssertionError, 'translation stopped before the fade finished'):
            self.check_show(records, BASELINE, FULL, direction='down', label='stop')

    def test_hide_blink_fails(self):
        records = hide_trace()
        records.insert(2, frame(55, 243, None))
        with self.assertRaisesRegex(AssertionError, 'blinked'):
            self.check_hide(records, BASELINE, FULL, label='blink')

    def test_hide_opacity_rising_fails(self):
        records = hide_trace()
        records[3]['sample'] = 254
        with self.assertRaisesRegex(AssertionError, 'opacity rose'):
            self.check_hide(records, BASELINE, FULL, label='rise')

    def test_hide_moving_fails(self):
        records = hide_trace()
        records[3]['top'] = 176
        records[4]['top'] = 175
        with self.assertRaisesRegex(AssertionError, 'hide moved the popup'):
            self.check_hide(records, BASELINE, FULL, label='move')

    def test_hide_moving_sideways_fails(self):
        records = hide_trace()
        records[3]['left'] = LEFT + 8
        records[4]['left'] = LEFT + 9
        with self.assertRaisesRegex(AssertionError, 'hide moved the popup'):
            self.check_hide(records, BASELINE, FULL, label='move-x')

    def test_hide_without_full_frame_fails(self):
        records = hide_trace()
        records[0]['sample'] = 252
        with self.assertRaisesRegex(AssertionError, 'close had no full frame'):
            self.check_hide(records, BASELINE, FULL, label='start')
        instant = [frame(0, 255), frame(20, 243, None), frame(40, 243, None)]
        instant[0]['sample'] = 243
        instant[0]['top'] = None
        with self.assertRaisesRegex(AssertionError, 'never painted before closing'):
            self.check_hide(instant, BASELINE, FULL, label='empty')

    def test_hide_without_fade_fails(self):
        records = [frame(0, 255), frame(50, 255), frame(70, 243, None), frame(90, 243, None)]
        with self.assertRaisesRegex(AssertionError, 'no full frame before it began fading'):
            self.check_hide(records, BASELINE, FULL, label='snap')

    def test_hide_staying_mounted_too_long_fails(self):
        records = [frame(0, 255), frame(50, 255), frame(60, 252), frame(75, 248),
                   frame(90, 245), frame(500, 243, None)]
        with self.assertRaisesRegex(AssertionError, 'stayed mounted'):
            self.check_hide(records, BASELINE, FULL, label='linger')

    def test_hide_without_unmount_fails(self):
        records = [frame(0, 255), frame(50, 255), frame(60, 252), frame(75, 248),
                   frame(90, 245)]
        with self.assertRaisesRegex(AssertionError, 'did not unmount after fading'):
            self.check_hide(records, BASELINE, FULL, label='stuck')

    def test_valid_instant_traces_pass(self):
        show = self.check_instant_show(
            [hidden(0), frame(60, 255), frame(80, 255)], BASELINE, FULL, label='instant')
        self.assertEqual(show['first_visible_ms'], 60)
        hide = self.check_instant_hide(
            [frame(0, 255), frame(20, 243, None), frame(40, 243, None)],
            BASELINE, FULL, label='instant')
        self.assertEqual(hide['gone_ms'], 20)

    def test_instant_fade_fails(self):
        with self.assertRaisesRegex(AssertionError, 'opening faded'):
            self.check_instant_show(
                [hidden(0), frame(60, 250), frame(80, 255)], BASELINE, FULL, label='fade')
        with self.assertRaisesRegex(AssertionError, 'closing faded'):
            self.check_instant_hide(
                [frame(0, 255), frame(20, 250), frame(40, 243, None)],
                BASELINE, FULL, label='fade')

    def test_instant_stuck_open_fails(self):
        with self.assertRaisesRegex(AssertionError, 'stayed mounted after closing'):
            self.check_instant_hide([frame(0, 255), frame(20, 255)], BASELINE, FULL, label='stuck')


@unittest.skipUnless(sys.platform == 'win32', 'Windows probe module')
class OverlayAssertionTests(unittest.TestCase):
    def setUp(self):
        from smoke_popup import check_overlay_hide, check_overlay_show
        self.check_overlay_show = check_overlay_show
        self.check_overlay_hide = check_overlay_hide

    def test_valid_overlay_traces_pass(self):
        show = self.check_overlay_show(
            overlay_show(), 243, 170, 243, 255, label='overlay-show')
        self.assertEqual(show['fade_ms'], 50.0)
        hide = self.check_overlay_hide(
            overlay_hide(), 243, 170, 243, 255, label='overlay-hide')
        self.assertEqual(hide['bg_restore_ms'], 50)
        self.assertEqual(hide['fade_ms'], 50.0)

    def test_overlay_never_appearing_fails(self):
        records = overlay_show()
        for record in records:
            record['bg'] = 243
            record['sample'] = 243
        with self.assertRaisesRegex(AssertionError, 'overlay never appeared'):
            self.check_overlay_show(records, 243, 170, 243, 255, label='none')

    def test_overlay_without_delay_fails(self):
        records = overlay_show()
        records[1]['ms'] = 10
        records[2]['ms'] = 20
        with self.assertRaisesRegex(AssertionError, 'first paint came only|invisible frames'):
            self.check_overlay_show(records, 243, 170, 243, 255, label='early')

    def test_overlay_starting_late_fails(self):
        records = overlay_show()
        records[2]['sample'] = 243
        records[3]['sample'] = 243
        records[4]['sample'] = 243
        records[5]['sample'] = 243
        records[6]['sample'] = 243
        with self.assertRaisesRegex(AssertionError, 'started at different times'):
            self.check_overlay_show(records, 243, 170, 243, 255, label='late')

    def test_overlay_lingering_into_child_fade_fails(self):
        records = overlay_hide()
        records[2]['bg'] = 170
        with self.assertRaisesRegex(AssertionError, 'overlay was still up|overlay faded'):
            self.check_overlay_hide(records, 243, 170, 243, 255, label='linger')

    def test_overlay_fading_with_child_fails(self):
        records = overlay_hide()
        records[2]['bg'] = 200
        records[3]['bg'] = 220
        with self.assertRaisesRegex(AssertionError, 'overlay faded with the child'):
            self.check_overlay_hide(records, 243, 170, 243, 255, label='fade')

    def test_overlay_hide_without_unmount_fails(self):
        records = overlay_hide()[:5]
        records[4]['sample'] = 245
        with self.assertRaisesRegex(AssertionError, 'did not unmount after fading'):
            self.check_overlay_hide(records, 243, 170, 243, 255, label='stuck')


if __name__ == '__main__':
    unittest.main()
