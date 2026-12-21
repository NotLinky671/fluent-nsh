"""Native pixel checks shared by editable Box specimens."""

import math


def assert_outline(frame, box, origin, scale, *, focused, elevation, where, joined=False):
    """Read the straight section and both caps in the same bottom rows."""
    x, y, width, height = box
    left, top = x - origin[0], y - origin[1]
    crop = frame.crop((left, top, left + width, top + height)).convert('RGB')
    centre = width // 2
    fill = crop.getpixel((centre, height - round(6 * scale)))
    ink = crop.getpixel((centre, height - 1))
    direction = tuple(b - a for a, b in zip(fill, ink))
    weight = sum(d * d for d in direction)
    assert weight >= 32 ** 2, f'{where}: no visible bottom stroke ({fill=} {ink=})'

    def coverage(rgb):
        return sum((c - a) * d for c, a, d in zip(rgb, fill, direction)) / weight

    # WinUI rounds the 1 and 2 DIP insets to whole device pixels. At
    # 150%, the official light crop has two strong grey rows or three blue
    # rows. Compare against straight-edge ink, not the Gallery's theme RGB.
    count = math.floor((2 if focused else 1) * scale + 0.5)
    caps = []
    for row in range(height - count, height):
        samples = [coverage(crop.getpixel((col, row))) for col in range(width)]
        assert samples[centre] >= 0.85, (
            f'{where}: weak row {row - height} ({samples[centre]:.2f} of bottom ink)')
        strong = [col for col, value in enumerate(samples) if value >= 0.75]
        assert strong[-1] - strong[0] + 1 == len(strong), (
            f'{where}: interrupted bottom stroke in row {row - height}')
        caps.append((strong[0], width - 1 - strong[-1]))
        if elevation:
            assert max(samples) <= 1.06, f'{where}: dark overlap in row {row - height}'

    if joined:
        assert all(max(pair) <= 1 for pair in caps), f'{where}: rounded list seam ({caps=})'
        return

    # A real cap is not where the straight tile used to stop (4 DIP in),
    # and the last row ends farther inward than the first on both sides.
    assert max(caps[0]) <= math.ceil((2 if focused else 3) * scale), (
        f'{where}: bottom band stops before the corners ({caps=})')
    if count > 1 and scale >= 1.5:
        assert all(first < last for first, last in zip(caps[0], caps[-1])), (
            f'{where}: bottom caps do not taper ({caps=})')
