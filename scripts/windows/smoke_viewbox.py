"""Verify that resizing the Viewbox cannot move its own slider during a drag."""
import time

from smoke_windows import enable_hidden_desktop, helpers, post
from specimen_cli import read_tree, run, save_frame


def check(probe):
    def slider():
        return next(node for node in read_tree(probe)
                    if node['role'] == 'ControlType.Slider' and node['name'] == 'Width/Height')

    initial = slider()
    bounds = initial['bounds']
    x, y, width, height = bounds
    ox, oy = helpers.client_origin(probe.hwnd)
    inset = 9 * probe.scale  # half the slider thumb
    travel = width - 2 * inset
    start = round(x - ox + inset + travel * (200 - 20) / (300 - 20))
    cy = round(y - oy + height - 16 * probe.scale)
    point = start | (cy << 16)
    post(probe.hwnd, 0x0200, 0, point)
    post(probe.hwnd, 0x0201, 1, point)
    previous = initial['range']['value']
    try:
        for turn, end in enumerate((-0.5, 0.2, -0.5, 0.0)):
            begin = (0.0, -0.5, 0.2, -0.5)[turn]
            direction = 1 if end > begin else -1
            for step in range(1, 13):
                delta = begin + (end - begin) * step / 12
                point = (start + round(travel * delta)) | (cy << 16)
                post(probe.hwnd, 0x0200, 1, point)
                time.sleep(0.04)
                current = slider()
                value = current['range']['value']
                assert current['bounds'] == bounds, (bounds, current['bounds'])
                assert (value - previous) * direction >= 0, (previous, value)
                previous = value
            assert abs(previous - (200 + 280 * end)) <= 3, previous
            save_frame(probe, f'turn-{turn}')
    finally:
        post(probe.hwnd, 0x0202, 0, point)


if __name__ == '__main__':
    enable_hidden_desktop()
    run('viewbox', check)
