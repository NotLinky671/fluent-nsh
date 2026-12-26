"""Exercise the standalone ColorPicker specimen (the WinUI Gallery page).

The page puts the picker on the left and the gallery's option column on the
right: visibility checkboxes, the spectrum-shape radios and a rectangle filled
with the chosen color.  The probe drives everything with window messages and
UI Automation only: no real pointer is moved, no window is activated and the
window is never moved.  It covers the initial tree, geometry, pointer drags,
keyboard, channel / hex / alpha text entry, the alpha enable path, every
visibility checkbox, the More button, the Ring shape and the three themes.
"""

import argparse
import math
import sys
import time
from pathlib import Path

from smoke_windows import ROOT, specimen, click, eventually, helpers, key, post

SLIDER = 'ControlType.Slider'
EDIT = 'ControlType.Edit'
CHECKBOX = 'ControlType.CheckBox'
RADIO = 'ControlType.RadioButton'
TEXT = 'ControlType.Text'
COMBO = 'ControlType.ComboBox'
BUTTON = 'ControlType.Button'
LISTITEM = 'ControlType.ListItem'

LEFT, UP, RIGHT, DOWN = 0x25, 0x26, 0x27, 0x28
HOME, END, BACK = 0x24, 0x23, 0x08

OPTIONS = ('IsMoreButtonVisible', 'IsColorSliderVisible',
           'IsColorChannelTextInputVisible', 'IsHexInputVisible',
           'Alpha Enabled', 'IsAlphaSliderVisible', 'IsAlphaTextInputVisible')


# ---- tree helpers -------------------------------------------------------

def tree(probe):
    # UIA can briefly throw while a control is mid-repaint (GetCurrentPropertyValue);
    # retry the snapshot instead of failing the whole run.
    for attempt in range(20):
        try:
            return probe.automation.request('tree')
        except AssertionError:
            if attempt == 19:
                raise
            time.sleep(0.05)


def matching(nodes, name, role):
    return [n for n in nodes if n['name'] == name and n['role'] == role]


def one(probe, name, role):
    # A tree read can catch the window mid-repaint (a control briefly absent);
    # give a single lookup a moment to settle before declaring it missing.
    for attempt in range(20):
        hits = matching(tree(probe), name, role)
        if len(hits) == 1:
            return hits[0]
        if attempt == 19:
            assert len(hits) == 1, f'{name!r} ({role}) appears {len(hits)} times in UIA'
        time.sleep(0.05)


def there(probe, name, role):
    return bool(matching(tree(probe), name, role))


def wait_gone(probe, name, role, what=None):
    eventually(lambda: not there(probe, name, role), what or f'{name} never disappeared')


def wait_there(probe, name, role, what=None):
    eventually(lambda: there(probe, name, role), what or f'{name} never appeared')


def box(probe, name, role):
    """The element box relative to the client area, in physical pixels."""
    x, y, w, h = one(probe, name, role)['bounds']
    ox, oy = helpers.client_origin(probe.hwnd)
    return x - ox, y - oy, w, h


def click_node(probe, name, role):
    x, y, w, h = box(probe, name, role)
    click(probe.hwnd, round(x + w / 2), round(y + h / 2))


def slider(probe, name):
    return one(probe, name, SLIDER)['range']['value']


def field(probe, name):
    return one(probe, name, EDIT)['value']


def checkbox(probe, name):
    return one(probe, name, CHECKBOX)['toggle']


def wait_slider(probe, name, expected, tolerance=0.05):
    eventually(lambda: abs(slider(probe, name) - expected) <= tolerance,
               f'{name} never read {expected} (last {slider(probe, name)})')


def wait_field(probe, name, expected):
    eventually(lambda: field(probe, name) == expected,
               f'{name} never read {expected!r} (last {field(probe, name)!r})')


# ---- colour arithmetic (mirrors color_picker.rs / WinUI ColorConversion) --

def hsv_to_rgb(hue, saturation, value):
    h = hue % 360.0
    s = min(max(saturation, 0.0), 1.0)
    v = min(max(value, 0.0), 1.0)
    chroma = s * v
    lo = v - chroma
    if chroma <= 0.0:
        return lo, lo, lo
    sextant = math.floor(h / 60.0)
    f = h / 60.0 - sextant
    if sextant == 0: return lo + chroma, lo + chroma * f, lo
    if sextant == 1: return lo + chroma * (1.0 - f), lo + chroma, lo
    if sextant == 2: return lo, lo + chroma, lo + chroma * f
    if sextant == 3: return lo, lo + chroma * (1.0 - f), lo + chroma
    if sextant == 4: return lo + chroma * f, lo, lo + chroma
    return lo + chroma, lo, lo + chroma * (1.0 - f)


def rgb_of(hue, saturation, value=1.0):
    """The 0..255 bytes the picker writes for this HSV triple."""
    return tuple(int(math.floor(c * 255.0 + 0.5)) for c in hsv_to_rgb(hue, saturation, value))


def hex_of(rgb, alpha=None):
    body = '%02X%02X%02X' % rgb
    return '#' + body if alpha is None else '#%02X' % alpha + body


def hex_channels(value):
    """The RGB bytes of a six digit hex colour (no leading '#')."""
    body = value.lstrip('#')
    return tuple(int(body[i:i + 2], 16) for i in (0, 2, 4))


def rgb_fields(probe):
    return tuple(int(field(probe, name)) for name in ('Red', 'Green', 'Blue'))


# ---- pixel helpers --------------------------------------------------------

def pixel(image, x, y):
    return image.getpixel((int(x), int(y)))[:3]


def near(actual, expected, tolerance=3):
    return all(abs(a - e) <= tolerance for a, e in zip(actual, expected))


def assert_pixel(image, point, expected, tolerance=3, what=''):
    got = pixel(image, *point)
    assert near(got, expected, tolerance), f'{what}: pixel {point} is {got}, wanted {expected} ±{tolerance}'


def spectrum_point(probe, fx, fy):
    """A physical pixel inside the spectrum at that fraction of its box."""
    left, top, width, height = box(probe, 'Color spectrum', SLIDER)
    return round(left + fx * width), round(top + fy * height)


def preview_center(probe):
    """The centre of the 44 DIP preview strip right of the spectrum."""
    left, top, width, height = box(probe, 'Color spectrum', SLIDER)
    gap = round(12 * probe.scale)
    half = round(22 * probe.scale)
    return left + width + gap + half, top + height // 2


def rectangle_center(probe):
    """The centre of the gallery's colour rectangle under its label."""
    x, y, w, h = box(probe, 'ColorPicker applied on a Rectangle', TEXT)
    return x + 40, y + h + round(12 * probe.scale) + round(50 * probe.scale)


def press(probe, point):
    post(probe.hwnd, 0x0200, 0, point[0] | (point[1] << 16))
    post(probe.hwnd, 0x0201, 1, point[0] | (point[1] << 16))


def move_to(probe, point, buttons=1):
    post(probe.hwnd, 0x0200, buttons, point[0] | (point[1] << 16))


def release(probe, point):
    post(probe.hwnd, 0x0202, 0, point[0] | (point[1] << 16))


def drag(probe, start, end, steps=6):
    press(probe, start)
    time.sleep(0.05)
    for i in range(1, steps + 1):
        move_to(probe, (round(start[0] + (end[0] - start[0]) * i / steps),
                        round(start[1] + (end[1] - start[1]) * i / steps)))
        time.sleep(0.02)
    time.sleep(0.05)
    release(probe, end)


# ---- interactions ---------------------------------------------------------

def click_spectrum(probe, fx, fy):
    point = spectrum_point(probe, fx, fy)
    click(probe.hwnd, point[0], point[1])
    return point


def replace_text(probe, name, text, role=EDIT):
    """Focus the field, delete what is there and type `text`."""
    for attempt in range(4):
        probe.automation.request('focus ' + name + '\t' + role)
        eventually(lambda: one(probe, name, role)['focused'], f'{name} never got focus')
        # A posted key can land while the focus change is still being handled;
        # verify the edit and repeat the whole replace if a key was dropped.
        for _ in range(len(field(probe, name))):
            key(probe.hwnd, BACK)
            time.sleep(0.03)
        probe.type_text(text)
        time.sleep(0.08)
        current = field(probe, name)
        # Hex adds '#' on demand; other fields keep exactly what was typed.
        if current == text or (name == 'Hex' and current == '#' + text):
            return
    raise AssertionError(f'{name} never accepted {text!r} (last {field(probe, name)!r})')


def assert_initial(probe):
    nodes = tree(probe)
    names = {(n['name'], n['role']) for n in nodes}
    for name in ('Color spectrum', 'Value'):
        assert (name, SLIDER) in names, f'missing {name} slider'
    assert ('Opacity', SLIDER) not in names, 'alpha slider must start hidden'
    assert ('Color representation', COMBO) in names
    assert ('More', BUTTON) not in names and ('Less', BUTTON) not in names
    for name in ('Hex', 'Red', 'Green', 'Blue'):
        assert (name, EDIT) in names, f'missing {name} field'
    assert ('Hue', EDIT) not in names and ('Saturation', EDIT) not in names
    assert ('Opacity', EDIT) not in names
    for name in OPTIONS:
        assert (name, CHECKBOX) in names, f'missing checkbox {name}'
    assert ('ColorPicker applied on a Rectangle', TEXT) in names
    assert ('Colorspectrum shape', TEXT) in names
    assert one(probe, 'Box', RADIO)['selected'] and not one(probe, 'Ring', RADIO)['selected']

    states = {name: checkbox(probe, name) for name in OPTIONS}
    assert states == {'IsMoreButtonVisible': 'Off', 'IsColorSliderVisible': 'On',
                      'IsColorChannelTextInputVisible': 'On', 'IsHexInputVisible': 'On',
                      'Alpha Enabled': 'Off', 'IsAlphaSliderVisible': 'On',
                      'IsAlphaTextInputVisible': 'On'}, states
    for name in ('IsAlphaSliderVisible', 'IsAlphaTextInputVisible'):
        assert not one(probe, name, CHECKBOX)['enabled'], f'{name} must wait for Alpha Enabled'

    assert field(probe, 'Hex') == '#FFFFFF'
    assert rgb_fields(probe) == (255, 255, 255)
    assert slider(probe, 'Value') == 100
    spectrum = one(probe, 'Color spectrum', SLIDER)['range']
    assert (spectrum['minimum'], spectrum['maximum']) == (0, 359), spectrum
    assert abs(spectrum['value']) < 0.01, spectrum


def assert_geometry(probe, case_name='light'):
    scale = probe.scale
    canvas = CASES[case_name]['canvas']
    left, top, width, height = box(probe, 'Color spectrum', SLIDER)
    assert (width, height) == (round(256 * scale), round(256 * scale)), (width, height)
    vx, vy, vw, vh = box(probe, 'Value', SLIDER)
    # The slider spans the whole 312 DIP picker (spectrum plus preview strip).
    assert vw == round(312 * scale) and vh == round(32 * scale), (vw, vh)
    assert vy == top + height + round(16 * scale), '16 DIP gap above the value slider'
    assert abs(vx - left) <= 1, 'the value slider starts at the spectrum edge'
    combo = box(probe, 'Color representation', COMBO)
    assert combo[2] == round(120 * scale), combo
    assert abs(combo[1] - (vy + vh + round(6 * scale))) <= round(2 * scale), combo
    hexbox = box(probe, 'Hex', EDIT)
    assert abs(hexbox[2] - round(132 * scale)) <= round(2 * scale), hexbox
    # The preview strip is 44 DIP wide with a 12 DIP gap after the spectrum.
    cx, cy = preview_center(probe)
    frame = probe.capture('geometry')
    assert_pixel(frame, (cx, cy), (255, 255, 255), what='preview centre')
    gap_x = left + width + round(4 * scale)
    assert_pixel(frame, (gap_x, cy), canvas, what='gap before preview')
    # The gallery rectangle is filled with the chosen (white) colour.
    assert_pixel(frame, rectangle_center(probe), (255, 255, 255), what='rectangle sample')


def assert_pointer(probe):
    scale = probe.scale
    point = click_spectrum(probe, 0.75, 0.5)
    left, top, width, height = box(probe, 'Color spectrum', SLIDER)
    hue = (point[0] - left) / width * 359.0
    wait_slider(probe, 'Color spectrum', hue, tolerance=1.0)
    observed = slider(probe, 'Color spectrum')
    assert abs(observed - hue) <= 1.0, (observed, hue)
    rgb = rgb_of(observed, 0.5)
    wait_field(probe, 'Hex', hex_of(rgb))
    assert rgb_fields(probe) == rgb, (rgb_fields(probe), rgb)
    frame = probe.capture('spectrum-click')
    assert_pixel(frame, preview_center(probe), rgb, what='preview after spectrum click')
    assert_pixel(frame, rectangle_center(probe), rgb, what='rectangle after spectrum click')

    # Press, move in steps and release: the release point is the colour.
    end = spectrum_point(probe, 0.25, 0.25)
    drag(probe, point, end)
    hue = (end[0] - left) / width * 359.0
    wait_slider(probe, 'Color spectrum', hue, tolerance=1.0)
    observed = slider(probe, 'Color spectrum')
    rgb = rgb_of(observed, 0.75)
    wait_field(probe, 'Hex', hex_of(rgb))
    assert rgb_fields(probe) == rgb
    frame = probe.capture('spectrum-drag')
    assert_pixel(frame, preview_center(probe), rgb, what='preview after spectrum drag')

    # The value slider is a 32 DIP band: its thumb centre travels 256 - 18 DIP.
    vx, vy, vw, vh = box(probe, 'Value', SLIDER)
    x = round(vx + 0.25 * (vw - 18 * scale) + 9 * scale)
    y = round(vy + vh / 2)
    click(probe.hwnd, x, y)
    wait_slider_25 = lambda: abs(slider(probe, 'Value') - 25.0) <= 1.5
    eventually(wait_slider_25, f'Value never read ~25 (last {slider(probe, 'Value')})')
    value = slider(probe, 'Value') / 100.0
    rgb = rgb_of(observed, 0.75, value)
    wait_field(probe, 'Hex', hex_of(rgb))
    frame = probe.capture('value-slider')
    assert_pixel(frame, preview_center(probe), rgb, what='preview after value click')
    return observed, value


def assert_keyboard(probe):
    # A spectrum click leaves keyboard focus on the spectrum itself.
    click_spectrum(probe, 0.5, 0.5)
    eventually(lambda: one(probe, 'Color spectrum', SLIDER)['focused'], 'spectrum never focused')
    hue = slider(probe, 'Color spectrum')
    value = slider(probe, 'Value') / 100.0
    key(probe.hwnd, RIGHT)
    wait_slider(probe, 'Color spectrum', min(hue + 1.0, 359.0))
    key(probe.hwnd, LEFT)
    wait_slider(probe, 'Color spectrum', hue)
    # Up raises saturation, Down lowers it (1% steps).
    key(probe.hwnd, UP)
    eventually(lambda: field(probe, 'Hex') != hex_of(rgb_of(hue, 0.5, value)),
               'Up did not change the colour')
    key(probe.hwnd, DOWN)
    wait_field(probe, 'Hex', hex_of(rgb_of(hue, 0.5, value)))
    # Hue wraps at the boundary: a sub-degree hue steps to 0, then to 359,
    # then back to 0.
    click_spectrum(probe, 0.01, 0.5)
    assert slider(probe, 'Color spectrum') < 5.0, slider(probe, 'Color spectrum')
    for _ in range(8):
        if slider(probe, 'Color spectrum') <= 0.0:
            break
        key(probe.hwnd, LEFT)
        time.sleep(0.05)
    wait_slider(probe, 'Color spectrum', 0.0, tolerance=0.01)
    key(probe.hwnd, LEFT)
    wait_slider(probe, 'Color spectrum', 359.0, tolerance=0.01)
    key(probe.hwnd, RIGHT)
    wait_slider(probe, 'Color spectrum', 0.0, tolerance=0.01)

    # Value slider keys: Home 0, End 100, Right +1%.
    probe.automation.request('focus Value')
    eventually(lambda: one(probe, 'Value', SLIDER)['focused'], 'Value slider never focused')
    key(probe.hwnd, HOME)
    wait_slider(probe, 'Value', 0.0)
    wait_field(probe, 'Hex', '#000000')
    key(probe.hwnd, END)
    wait_slider(probe, 'Value', 100.0)
    key(probe.hwnd, RIGHT)
    wait_slider(probe, 'Value', 100.0)
    key(probe.hwnd, LEFT)
    wait_slider(probe, 'Value', 99.0)
    key(probe.hwnd, END)
    wait_slider(probe, 'Value', 100.0)


def assert_text_entry(probe):
    # Hex: the field is a six digit hex colour, "#" added on demand.
    replace_text(probe, 'Hex', '00FF00')
    wait_field(probe, 'Hex', '#00FF00')
    eventually(lambda: rgb_fields(probe) == (0, 255, 0), f'RGB never 0,255,0: {rgb_fields(probe)}')
    wait_slider(probe, 'Color spectrum', 120.0, tolerance=0.05)
    assert slider(probe, 'Value') == 100
    # Red: a valid edit applies while typing and rewrites the other fields.
    replace_text(probe, 'Red', '128')
    wait_field(probe, 'Red', '128')
    eventually(lambda: rgb_fields(probe) == (128, 255, 0), f'RGB never 128,255,0: {rgb_fields(probe)}')
    wait_field(probe, 'Hex', '#80FF00')
    # An out of range entry is not applied, stays in the field until focus
    # leaves the whole text grid, then the canonical text returns.
    replace_text(probe, 'Red', '300')
    wait_field(probe, 'Red', '300')
    # "3" and "30" were valid prefixes and applied while typing; the final
    # out-of-range "300" leaves the colour at that last valid value.
    wait_field(probe, 'Hex', '#1EFF00')
    probe.automation.request('focus Value')
    wait_field(probe, 'Red', '30')
    replace_text(probe, 'Red', '0')
    wait_field(probe, 'Hex', '#00FF00')

    # HSV: the combo box swaps the three channel fields for H / S / V.
    click_node(probe, 'Color representation', COMBO)
    eventually(lambda: there(probe, 'HSV', LISTITEM), 'the representation popup never opened')
    click_node(probe, 'HSV', LISTITEM)
    wait_there(probe, 'Hue', EDIT)
    assert not there(probe, 'Red', EDIT), 'RGB fields must be replaced by HSV'
    assert field(probe, 'Hue') == '120' and field(probe, 'Saturation') == '100' and field(probe, 'Value') == '100'
    replace_text(probe, 'Hue', '240')
    wait_field(probe, 'Hex', '#0000FF')
    replace_text(probe, 'Saturation', '50')
    wait_field(probe, 'Hex', '#8080FF')
    # The value slider is also called "Value"; focus the text box by type.
    replace_text(probe, 'Value', '50', role=EDIT)
    wait_field(probe, 'Hex', '#404080')
    # Back to RGB through the same combo box.
    click_node(probe, 'Color representation', COMBO)
    eventually(lambda: there(probe, 'RGB', LISTITEM), 'the representation popup never opened')
    click_node(probe, 'RGB', LISTITEM)
    wait_there(probe, 'Red', EDIT)
    assert not there(probe, 'Hue', EDIT)
    assert rgb_fields(probe) == (64, 64, 128), rgb_fields(probe)


def assert_alpha(probe):
    toggle = lambda: probe.automation.request('toggle Alpha Enabled')
    toggle()
    wait_there(probe, 'Opacity', SLIDER)
    wait_there(probe, 'Opacity', EDIT)
    assert checkbox(probe, 'Alpha Enabled') == 'On'
    assert one(probe, 'IsAlphaSliderVisible', CHECKBOX)['enabled']
    assert one(probe, 'IsAlphaTextInputVisible', CHECKBOX)['enabled']
    assert field(probe, 'Opacity') == '100%'
    assert slider(probe, 'Opacity') == 100
    assert field(probe, 'Hex') == '#FF404080', field(probe, 'Hex')
    assert rgb_fields(probe) == (64, 64, 128)

    # Opacity slider: click its middle -> 50%, hex alpha byte 0x80.
    ox, oy, ow, oh = box(probe, 'Opacity', SLIDER)
    scale = probe.scale
    x = round(ox + 0.5 * (ow - 18 * scale) + 9 * scale)
    y = round(oy + oh / 2)
    click(probe.hwnd, x, y)
    eventually(lambda: abs(slider(probe, 'Opacity') - 50.0) <= 1.5,
               f'Opacity never read ~50 (last {slider(probe, 'Opacity')})')
    alpha = round(slider(probe, 'Opacity') / 100.0 * 255)
    wait_field(probe, 'Hex', '#%02X404080' % alpha)
    wait_field(probe, 'Opacity', f'{round(slider(probe, 'Opacity'))}%')
    frame = probe.capture('alpha-enabled')
    # A translucent colour is blended: the preview sits on the 4 DIP checker
    # (10% black tint over the 243 canvas) and the gallery rectangle on canvas.
    a = alpha / 255.0
    over_checker = tuple(round(a * c + (1 - a) * 243.0 * 0.9) for c in (64, 64, 128))
    over_canvas = tuple(round(a * c + (1 - a) * 243.0) for c in (64, 64, 128))
    got = pixel(frame, *preview_center(probe))
    assert near(got, over_checker) or near(got, over_canvas), \
        f'preview with 50% alpha is {got}, wanted {over_checker} or {over_canvas}'
    # The gallery rectangle lives in the right option column (251 in light).
    over_column = tuple(round(a * c + (1 - a) * 251.0) for c in (64, 64, 128))
    assert_pixel(frame, rectangle_center(probe), over_column, what='rectangle with 50% alpha')

    # Typing a percentage: raw text until the grid loses focus, then "NN%".
    replace_text(probe, 'Opacity', '25')
    wait_field(probe, 'Hex', '#40404080')
    wait_field(probe, 'Opacity', '25')
    probe.automation.request('focus Value')
    wait_field(probe, 'Opacity', '25%')
    wait_slider(probe, 'Opacity', 25.0, tolerance=0.05)

    # The two alpha checkboxes hide their own control, not the other.
    probe.automation.request('toggle IsAlphaSliderVisible')
    wait_gone(probe, 'Opacity', SLIDER)
    assert there(probe, 'Opacity', EDIT), 'hiding the alpha slider must keep its text field'
    probe.automation.request('toggle IsAlphaSliderVisible')
    wait_there(probe, 'Opacity', SLIDER)
    probe.automation.request('toggle IsAlphaTextInputVisible')
    wait_gone(probe, 'Opacity', EDIT)
    assert there(probe, 'Opacity', SLIDER), 'hiding the alpha text must keep its slider'
    probe.automation.request('toggle IsAlphaTextInputVisible')
    wait_there(probe, 'Opacity', EDIT)

    # Disabling alpha goes back to a six digit hex and hides both alpha parts.
    probe.automation.request('toggle Alpha Enabled')
    wait_gone(probe, 'Opacity', SLIDER)
    wait_gone(probe, 'Opacity', EDIT)
    assert field(probe, 'Hex') == '#404080', field(probe, 'Hex')
    assert not one(probe, 'IsAlphaSliderVisible', CHECKBOX)['enabled']
    # Re-enabling restores the alpha that was set (25%).
    probe.automation.request('toggle Alpha Enabled')
    wait_there(probe, 'Opacity', SLIDER)
    assert field(probe, 'Opacity') == '25%'
    assert field(probe, 'Hex') == '#40404080'


def assert_visibility(probe):
    # Colour slider off hides the third-dimension slider and nothing else.
    probe.automation.request('toggle IsColorSliderVisible')
    wait_gone(probe, 'Value', SLIDER)
    assert there(probe, 'Color spectrum', SLIDER)
    assert there(probe, 'Hex', EDIT)
    probe.automation.request('toggle IsColorSliderVisible')
    wait_there(probe, 'Value', SLIDER)

    # Channel text input off hides the combo and the RGB panel; hex stays.
    probe.automation.request('toggle IsColorChannelTextInputVisible')
    wait_gone(probe, 'Color representation', COMBO)
    wait_gone(probe, 'Red', EDIT)
    assert there(probe, 'Hex', EDIT), 'hex input stays when the channel inputs go'
    probe.automation.request('toggle IsColorChannelTextInputVisible')
    wait_there(probe, 'Color representation', COMBO)
    wait_there(probe, 'Red', EDIT)

    # Hex input off hides only the hex field.
    probe.automation.request('toggle IsHexInputVisible')
    wait_gone(probe, 'Hex', EDIT)
    assert there(probe, 'Red', EDIT)
    probe.automation.request('toggle IsHexInputVisible')
    wait_there(probe, 'Hex', EDIT)


def assert_more(probe):
    probe.automation.request('toggle IsMoreButtonVisible')
    wait_there(probe, 'More', BUTTON)
    assert not there(probe, 'Hex', EDIT), 'the text entry grid starts collapsed'
    assert not there(probe, 'Red', EDIT)
    probe.capture('more-collapsed')
    click_node(probe, 'More', BUTTON)
    wait_there(probe, 'Hex', EDIT)
    wait_there(probe, 'Less', BUTTON)
    assert there(probe, 'Red', EDIT)
    probe.capture('more-expanded')
    probe.snapshot('more-expanded')
    click_node(probe, 'Less', BUTTON)
    wait_gone(probe, 'Hex', EDIT)
    wait_there(probe, 'More', BUTTON)
    probe.automation.request('toggle IsMoreButtonVisible')
    wait_gone(probe, 'More', BUTTON)
    wait_there(probe, 'Hex', EDIT)


def assert_ring(probe):
    click_node(probe, 'Ring', RADIO)
    eventually(lambda: one(probe, 'Ring', RADIO)['selected'] and not one(probe, 'Box', RADIO)['selected'],
               'Ring never got selected')
    probe.capture('ring')
    # The ring is drawn at the current value: raise it to 100% (keyboard End on
    # the value slider) so the white centre really reads #FFFFFF.
    probe.automation.request('focus Value')
    eventually(lambda: one(probe, 'Value', SLIDER)['focused'], 'Value slider never focused')
    key(probe.hwnd, END)
    wait_slider(probe, 'Value', 100.0)
    # Alpha is still enabled from the alpha checks; turn it off for plain hex.
    probe.automation.request('toggle Alpha Enabled')
    wait_gone(probe, 'Opacity', SLIDER)
    left, top, width, height = box(probe, 'Color spectrum', SLIDER)
    cx, cy = left + width / 2, top + height / 2
    # Centre: saturation 0 -> white whatever the hue.  A click can land one
    # pixel off the exact centre, so a channel may be 254 rather than 255.
    click(probe.hwnd, round(cx), round(cy))
    eventually(lambda: min(hex_channels(field(probe, 'Hex'))) >= 250,
               f'ring centre is {field(probe, "Hex")}')
    # Right of centre at half the radius: hue 0 (red), saturation 50%.
    click(probe.hwnd, round(cx + width / 4), round(cy))
    # One pixel below the axis reads as 359 rather than 0.
    eventually(lambda: slider(probe, 'Color spectrum') <= 1.5 or slider(probe, 'Color spectrum') >= 358.5,
               f'ring right hue is {slider(probe, "Color spectrum")}')
    hue = slider(probe, 'Color spectrum')
    got = hex_channels(field(probe, 'Hex'))
    assert near(got, rgb_of(hue, 0.5), 3), f'ring right is {got}, hue {hue}'
    # Above centre: hue 270 (violet).
    click(probe.hwnd, round(cx), round(cy - height / 4))
    hue = slider(probe, 'Color spectrum')
    assert abs(hue - 270.0) <= 1.5, f'ring top hue is {hue}'
    eventually(lambda: near(hex_channels(field(probe, 'Hex')), rgb_of(hue, 0.5), 3),
               f'ring top is {field(probe, "Hex")}, hue {hue}')
    probe.capture('ring-click')
    click_node(probe, 'Box', RADIO)
    eventually(lambda: one(probe, 'Box', RADIO)['selected'], 'Box never got selected')


def assert_disabled(probe):
    spectrum = one(probe, 'Color spectrum', SLIDER)
    assert not spectrum['enabled'], 'the spectrum must be disabled'
    assert not one(probe, 'Value', SLIDER)['enabled']
    assert not one(probe, 'Hex', EDIT)['enabled']
    before = field(probe, 'Hex')
    click_spectrum(probe, 0.25, 0.25)
    time.sleep(0.2)
    assert field(probe, 'Hex') == before, 'a disabled spectrum must not change the colour'
    assert field(probe, 'Hex') == '#FFFFFF'
    probe.capture('disabled')


def assert_held_selection(probe):
    # Hue 240 at 50% saturation has a white selection stroke. Pressing on the
    # already selected point does not change the colour, so the only visible
    # difference is the pointer-held state. The ring must keep its resting
    # 16 DIP diameter instead of taking WinUI's 48 DIP PressedLarge size.
    point = click_spectrum(probe, 240.0 / 359.0, 0.5)
    left, top, width, height = box(probe, 'Color spectrum', SLIDER)
    wait_slider(probe, 'Color spectrum', (point[0] - left) / width * 359.0, tolerance=1.0)
    time.sleep(0.05)
    rest = probe.capture('selection-rest')
    press(probe, point)
    time.sleep(0.15)
    held = probe.capture('selection-held')
    try:
        scale = probe.scale
        reach = round(28 * scale)
        white = []
        changed = []
        for y in range(point[1] - reach, point[1] + reach + 1):
            for x in range(point[0] - reach, point[0] + reach + 1):
                if min(held.getpixel((x, y))) >= 245:
                    white.append((x, y))
                if rest.getpixel((x, y)) != held.getpixel((x, y)):
                    changed.append((x, y))
        assert white, 'no white selection stroke around the held spectrum point'
        wx = max(x for x, _ in white) - min(x for x, _ in white) + 1
        wy = max(y for _, y in white) - min(y for _, y in white) + 1
        expected = round(16 * scale)
        tolerance = round(2 * scale)
        assert abs(wx - expected) <= tolerance and abs(wy - expected) <= tolerance, \
            f'the held selection ring is {wx}x{wy} px, wanted about {expected} px (16 DIP)'
        if changed:
            dx = max(x for x, _ in changed) - min(x for x, _ in changed) + 1
            dy = max(y for _, y in changed) - min(y for _, y in changed) + 1
            limit = round(20 * scale)
            assert dx <= limit and dy <= limit, \
                f'pressing changed {dx}x{dy} px around the ring (limit {limit} px)'
        changed_text = f'{dx}x{dy} px' if changed else 'unchanged'
        print(f'held selection ring: {wx}x{wy} px, changed region: {changed_text}', flush=True)
    finally:
        release(probe, point)


# ---- appearances ---------------------------------------------------------

CASES = {
    'light': {'flags': ['--light'], 'canvas': (243, 243, 243), 'column': (251, 251, 251)},
    'dark': {'flags': ['--dark'], 'canvas': (32, 32, 32), 'column': (43, 43, 43)},
    'contrast': {'flags': ['--high-contrast-preview'], 'canvas': (0, 0, 0), 'column': (0, 0, 0)},
    'reduced': {'flags': ['--light', '--reduced-motion'], 'canvas': (243, 243, 243), 'column': (251, 251, 251)},
}


def assert_appearance(probe, case_name):
    case = CASES[case_name]
    frame = probe.capture(case_name)
    assert_pixel(frame, (8, 8), case['canvas'], what=f'{case_name} canvas')
    # The option column sits on the right and its background fills a large
    # part of that half (the checkboxes only cover some of it).
    right = frame.crop((frame.width // 2, 0, frame.width, frame.height)).convert('RGB')
    counts = right.getcolors(maxcolors=1 << 20) or []
    close = sum(n for n, colour in counts if near(colour, case['column'], 4))
    assert close > frame.width * frame.height // 8, \
        f'{case_name} option column: only {close} pixels near {case["column"]}'
    # A spectrum click still paints the preview and the gallery rectangle.
    point = click_spectrum(probe, 0.75, 0.5)
    left, top, width, height = box(probe, 'Color spectrum', SLIDER)
    hue = (point[0] - left) / width * 359.0
    eventually(lambda: abs(slider(probe, 'Color spectrum') - hue) <= 1.5,
               f'{case_name}: the spectrum click never landed')
    rgb = rgb_of(slider(probe, 'Color spectrum'), 0.5)
    wait_field(probe, 'Hex', hex_of(rgb))
    frame = probe.capture(f'{case_name}-changed')
    assert_pixel(frame, preview_center(probe), rgb, what=f'{case_name} preview')
    assert_pixel(frame, rectangle_center(probe), rgb, what=f'{case_name} rectangle')
    # The state change is immediate: no transition frame follows it.
    time.sleep(0.25)
    later = probe.capture(f'{case_name}-later')
    assert frame.tobytes() == later.tobytes(), f'{case_name}: the frame changed after 250 ms'
    probe.snapshot(case_name)


def one_case(case_name, out):
    with open(out / f'{case_name}.log', 'w') as log:
        with specimen(ROOT / 'target' / 'debug' / 'color_picker.exe', CASES[case_name]['flags'], out, log) as probe:
            assert_initial(probe)
            assert_geometry(probe, case_name)
            if case_name == 'light':
                assert_pointer(probe)
                assert_keyboard(probe)
                assert_text_entry(probe)
                assert_alpha(probe)
                assert_visibility(probe)
                assert_more(probe)
                assert_ring(probe)
                assert_held_selection(probe)
            else:
                assert_appearance(probe, case_name)


def disabled_case(out):
    with open(out / 'disabled.log', 'w') as log:
        with specimen(ROOT / 'target' / 'debug' / 'color_picker.exe', ['--light', '--probe-disabled'], out, log) as probe:
            assert_disabled(probe)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / 'probe' / 'color-picker')
    parser.add_argument('--case', action='append', choices=(*CASES, 'disabled'),
                        help='run only this case (repeat to select multiple; default: all)')
    arguments = parser.parse_args()
    arguments.out.mkdir(parents=True, exist_ok=True)
    for case in arguments.case or (*CASES, 'disabled'):
        print(f'--- {case}', flush=True)
        if case == 'disabled':
            disabled_case(arguments.out)
        else:
            one_case(case, arguments.out)
    print('ColorPicker specimen: ok', flush=True)


if __name__ == '__main__':
    main()
