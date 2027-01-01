"""Counterexamples for the WrapPanel layout assertions."""

import unittest

from smoke_wrap_panel import (
    HORIZONTAL_LAST,
    HORIZONTAL_NONE,
    VERTICAL_NONE,
    assert_layout,
    matches_layout,
)

SCALE = 1.5


def boxes_for(layout):
    """Synthetic pixel boxes for a relative layout at SCALE."""
    red_left, red_top = 40.0, 60.0
    boxes = {}
    for name, (left, top, width, height) in layout.items():
        x0 = red_left + left * SCALE
        y0 = red_top + top * SCALE
        boxes[name] = (
            round(x0), round(y0), round(x0 + width * SCALE), round(y0 + height * SCALE))
    return boxes


class WrapPanelLayoutTests(unittest.TestCase):
    def test_expected_layouts_pass(self):
        for layout in (HORIZONTAL_NONE, HORIZONTAL_LAST, VERTICAL_NONE):
            boxes = boxes_for(layout)
            self.assertTrue(matches_layout(boxes, SCALE, layout))
            assert_layout(boxes, SCALE, layout, 'expected')

    def test_stale_none_layout_is_rejected_after_last_stretch(self):
        boxes = boxes_for(HORIZONTAL_NONE)
        self.assertFalse(matches_layout(boxes, SCALE, HORIZONTAL_LAST))
        with self.assertRaises(AssertionError):
            assert_layout(boxes, SCALE, HORIZONTAL_LAST, 'stale')

    def test_wrong_wrap_row_is_rejected(self):
        # Green on row 1 instead of row 2 is not the official 132 DIP wrap.
        boxes = boxes_for({**HORIZONTAL_NONE, 'Green': (128.0, 0.0, 44.0, 44.0)})
        self.assertFalse(matches_layout(boxes, SCALE, HORIZONTAL_NONE))

    def test_unclipped_or_miscentered_vertical_layout_is_rejected(self):
        # An unclipped Orange, an unclipped Green, or a left-aligned Green
        # must fail.
        boxes = boxes_for({**VERTICAL_NONE, 'Orange': (66.0, 48.0, 60.0, 44.0)})
        self.assertFalse(matches_layout(boxes, SCALE, VERTICAL_NONE))
        boxes = boxes_for({**VERTICAL_NONE, 'Green': (74.0, 0.0, 44.0, 44.0)})
        self.assertFalse(matches_layout(boxes, SCALE, VERTICAL_NONE))
        boxes = boxes_for({**VERTICAL_NONE, 'Green': (66.0, 0.0, 40.0, 44.0)})
        self.assertFalse(matches_layout(boxes, SCALE, VERTICAL_NONE))

    def test_wrong_direction_is_rejected(self):
        # Vertical columns placed left to right for a horizontal expectation.
        boxes = boxes_for({**HORIZONTAL_NONE, 'Green': (0.0, 48.0, 44.0, 44.0),
                           'Orange': (48.0, 48.0, 60.0, 44.0), 'Blue': (0.0, 48.0, 80.0, 44.0)})
        self.assertFalse(matches_layout(boxes, SCALE, VERTICAL_NONE))


if __name__ == '__main__':
    unittest.main()
