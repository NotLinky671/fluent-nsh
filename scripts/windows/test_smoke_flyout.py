"""Counterexamples for the Flyout motion assertions."""

import sys
import unittest

FULL = 249
BASE = 57


def record(ms, *, top=BASE, left=BASE, sample=FULL):
    return {
        'ms': ms,
        'top': top,
        'left': left,
        'right': left + 355,
        'bottom': top + 96,
        'sample': [sample, sample, sample],
    }


def hidden(ms):
    return {
        'ms': ms,
        'top': None,
        'left': None,
        'right': None,
        'bottom': None,
        'sample': None,
    }


def show_trace(axis='top', direction='up'):
    """A valid PopupThemeTransition trace for one slide axis and direction."""
    times = [100, 140, 180, 220, 260, 300, 500]
    samples = [20, 70, 130, 190, 230, FULL, FULL]
    if direction in ('up', 'left'):
        values = [75, 72, 69, 66, 62, BASE, BASE]
    else:
        values = [39, 42, 45, 48, 52, BASE, BASE]
    records = [hidden(0)]
    for ms, value, sample in zip(times, values, samples):
        if axis == 'top':
            records.append(record(ms, top=value, sample=sample))
        else:
            records.append(record(ms, left=value, sample=sample))
    return records


def hide_trace(axis='top'):
    """A valid 83 ms close fade that holds the settled position."""
    samples = [FULL, 190, 110, 30]
    times = [0, 30, 60, 90]
    records = []
    for ms, sample in zip(times, samples):
        if axis == 'top':
            records.append(record(ms, top=BASE, sample=sample))
        else:
            records.append(record(ms, left=BASE, sample=sample))
    records.append(hidden(120))
    return records


@unittest.skipUnless(sys.platform == 'win32', 'Windows probe module')
class MotionAssertionTests(unittest.TestCase):
    def setUp(self):
        from smoke_flyout import check_hide, check_show
        self.check_show = check_show
        self.check_hide = check_hide

    def test_valid_traces_pass(self):
        up = self.check_show(show_trace('top', 'up'), FULL, 'up', 'top', label='up')
        down = self.check_show(show_trace('top', 'down'), FULL, 'down', 'top', label='down')
        right = self.check_show(show_trace('left', 'right'), FULL, 'right', 'left', label='right')
        left = self.check_show(show_trace('left', 'left'), FULL, 'left', 'left', label='left')
        self.assertEqual(up['visible_travel_px'], 18)
        self.assertEqual(down['visible_travel_px'], 18)
        self.assertEqual(right['visible_travel_px'], 18)
        self.assertEqual(left['visible_travel_px'], 18)
        self.assertGreater(up['first_top'], up['final_top'])
        self.assertLess(down['first_top'], down['final_top'])
        self.assertLess(right['first_left'], right['final_left'])
        self.assertGreater(left['first_left'], left['final_left'])
        self.assertEqual(up['delay_ms'], 100.0)
        self.assertEqual(up['fade_ms'], 200.0)
        hide = self.check_hide(hide_trace(), FULL, 'top', label='hide')
        self.assertEqual(hide['top'], BASE)
        self.assertEqual(hide['samples'], [FULL, 190, 110, 30])
        self.assertEqual(hide['fade_ms'], 90.0)
        horizontal = self.check_hide(hide_trace('left'), FULL, 'left', label='hide-left')
        self.assertEqual(horizontal['left'], BASE)

    def test_wrong_slide_direction_fails(self):
        with self.assertRaisesRegex(AssertionError, 'smaller starting top'):
            self.check_show(show_trace('top', 'up'), FULL, 'down', 'top', label='wrong-down')
        with self.assertRaisesRegex(AssertionError, 'larger starting top'):
            self.check_show(show_trace('top', 'down'), FULL, 'up', 'top', label='wrong-up')
        with self.assertRaisesRegex(AssertionError, 'larger starting left'):
            self.check_show(show_trace('left', 'right'), FULL, 'left', 'left', label='wrong-left')
        with self.assertRaisesRegex(AssertionError, 'smaller starting left'):
            self.check_show(show_trace('left', 'left'), FULL, 'right', 'left', label='wrong-right')

    def test_slide_on_the_wrong_axis_fails(self):
        with self.assertRaisesRegex(AssertionError, 'smaller starting left'):
            self.check_show(show_trace('top', 'up'), FULL, 'right', 'left', label='vertical-only')

    def test_backward_slide_motion_fails(self):
        records = show_trace('top', 'up')
        records[4]['top'], records[5]['top'] = records[5]['top'], records[4]['top']
        with self.assertRaisesRegex(AssertionError, 'top moved backward'):
            self.check_show(records, FULL, 'up', 'top', label='backward-top')
        horizontal = show_trace('left', 'right')
        horizontal[4]['left'], horizontal[5]['left'] = (
            horizontal[5]['left'], horizontal[4]['left']
        )
        with self.assertRaisesRegex(AssertionError, 'left moved backward'):
            self.check_show(horizontal, FULL, 'right', 'left', label='backward-left')

    def test_skipped_intermediate_positions_fail(self):
        records = [hidden(0), record(100, top=75, sample=20), record(500, top=BASE, sample=FULL)]
        with self.assertRaisesRegex(AssertionError, 'too few intermediate positions'):
            self.check_show(records, FULL, 'up', 'top', label='jump')

    def test_missing_delay_fails(self):
        records = show_trace('top', 'up')
        records[1]['ms'] = 20
        with self.assertRaisesRegex(AssertionError, 'first paint came only'):
            self.check_show(records, FULL, 'up', 'top', label='no-delay')
        no_hidden = show_trace('top', 'up')[1:]
        with self.assertRaisesRegex(AssertionError, 'expected invisible popup frames'):
            self.check_show(no_hidden, FULL, 'up', 'top', label='no-hidden')

    def test_skipped_fade_fails(self):
        records = show_trace('top', 'up')
        for item in records[1:]:
            item['sample'] = [FULL, FULL, FULL]
        with self.assertRaisesRegex(AssertionError, 'opacity fade took'):
            self.check_show(records, FULL, 'up', 'top', label='no-fade')

    def test_too_few_intermediate_opacity_samples_fail(self):
        records = show_trace('top', 'up')
        for item, sample in zip(records[1:], [20, 40, 230, 249, 249, 249, 249]):
            item['sample'] = [sample, sample, sample]
        with self.assertRaisesRegex(AssertionError, 'too few intermediate opacity samples'):
            self.check_show(records, FULL, 'up', 'top', label='few-samples')

    def test_translation_too_short_fails(self):
        records = show_trace('top', 'up')
        for item, ms in zip(records[1:], [100, 110, 120, 130, 140, 150, 500]):
            item['ms'] = ms
        with self.assertRaisesRegex(AssertionError, 'translation was only observable'):
            self.check_show(records, FULL, 'up', 'top', label='fast-translation')

    def test_fade_too_slow_fails(self):
        records = show_trace('top', 'up')
        for item, ms in zip(records[1:], [100, 200, 300, 400, 500, 600, 700]):
            item['ms'] = ms
        with self.assertRaisesRegex(AssertionError, 'opacity fade took 500.0 ms'):
            self.check_show(records, FULL, 'up', 'top', label='slow-fade')

    def test_translation_stopping_before_fade_finishes_fails(self):
        records = show_trace('top', 'up')
        records[-1]['ms'] = 310
        with self.assertRaisesRegex(AssertionError, 'translation stopped before the fade finished'):
            self.check_show(records, FULL, 'up', 'top', label='stops-early')

    def test_hide_moving_fails(self):
        records = hide_trace('top')
        records[2]['top'] = 60
        with self.assertRaisesRegex(AssertionError, 'hide moved the popup during the fade'):
            self.check_hide(records, FULL, 'top', label='hide-move')
        horizontal = hide_trace('left')
        horizontal[2]['left'] = 60
        with self.assertRaisesRegex(AssertionError, 'hide moved the popup during the fade'):
            self.check_hide(horizontal, FULL, 'left', label='hide-move-left')

    def test_hide_without_fade_fails(self):
        records = [record(0, sample=FULL), record(20, sample=FULL), hidden(30)]
        with self.assertRaisesRegex(AssertionError, 'no full frame before it began fading'):
            self.check_hide(records, FULL, 'top', label='hide-jump')

    def test_hide_vanishing_without_fading_fails(self):
        records = [record(0, sample=FULL), record(30, sample=180), hidden(40)]
        with self.assertRaisesRegex(AssertionError, 'popup vanished without fading'):
            self.check_hide(records, FULL, 'top', label='hide-cut')

    def test_hide_brightening_fails(self):
        records = hide_trace()
        records[2]['sample'] = [235, 235, 235]
        with self.assertRaisesRegex(AssertionError, 'opacity rose during hide'):
            self.check_hide(records, FULL, 'top', label='hide-rise')

    def test_hide_unmounting_mid_fade_fails(self):
        records = hide_trace()
        records.insert(2, hidden(45))
        with self.assertRaisesRegex(AssertionError, 'vanished while closing'):
            self.check_hide(records, FULL, 'top', label='hide-gap')
        blink = hide_trace()
        blink.insert(1, hidden(15))
        with self.assertRaisesRegex(AssertionError, 'vanished while closing'):
            self.check_hide(blink, FULL, 'top', label='hide-blink')

    def test_hide_without_unmount_fails(self):
        records = hide_trace()[:-1]
        with self.assertRaisesRegex(AssertionError, 'did not unmount after fading'):
            self.check_hide(records, FULL, 'top', label='stuck')

    def test_hide_staying_mounted_too_long_fails(self):
        records = hide_trace()
        records[-1]['ms'] = 500
        with self.assertRaisesRegex(AssertionError, 'stayed mounted'):
            self.check_hide(records, FULL, 'top', label='lingering')

    def test_hide_fade_too_slow_fails(self):
        records = [
            record(0, sample=FULL),
            record(150, sample=190),
            record(300, sample=110),
            record(420, sample=30),
            hidden(450),
        ]
        with self.assertRaisesRegex(AssertionError, 'opacity fade took 420.0 ms'):
            self.check_hide(records, FULL, 'top', label='slow-hide')

    def test_hide_without_any_visible_frame_fails(self):
        with self.assertRaisesRegex(AssertionError, 'never painted before closing'):
            self.check_hide([hidden(0)], FULL, 'top', label='empty')


if __name__ == '__main__':
    unittest.main()
