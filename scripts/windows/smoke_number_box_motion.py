"""Sample the NumberBox spin-button fill and field focus border.

The button rests transparent (the field surface shows through); the subtle
fill under the pointer and while pressed is the only animated property of the
control (the upstream DefaultRepeatButtonStyle's 83 ms BrushTransition).
This recorder reads the screen pixel inside the Inline up button while the
pointer enters, leaves, presses, releases and interrupts a fade, then repeats
the hover in --reduced-motion. Also record the field's discrete focus and
blur changes at the bottom edge. Run the ordinary smoke_number_box.py first.
"""

import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "windows"))

import smoke_number_box as nb
from smoke_windows import g, u

OUT = ROOT / "target" / "probe" / "number-box" / "motion"
OUT.mkdir(parents=True, exist_ok=True)
LINES = []


def report(text):
    LINES.append(text)
    print(text, flush=True)


def trace(duration_ms, x, y, hdc):
    """Return (milliseconds since trigger, red channel) whenever the pixel changes."""
    runs = []
    last = None
    start = time.perf_counter()
    while True:
        elapsed = (time.perf_counter() - start) * 1000.0
        if elapsed >= duration_ms:
            break
        value = g.GetPixel(hdc, x, y)
        colour = (value & 0xFF, (value >> 8) & 0xFF)
        if colour != last:
            runs.append((round(elapsed, 1), colour[0]))
            last = colour
    return runs


def run(case, flags, reduced):
    with nb.running_case(OUT, case, flags) as probe:
        nodes = nb.tree(probe)
        button = [b for b in nb.buttons(nodes)
                  if b["name"] == "Increase" and nb.center_inside(
                      b, nb.node_from(nodes, "Inline", nb.SPINNER))][0]
        bx, by, bw, bh = button["bounds"]
        x, y = bx + 8, round(by + bh / 2)  # inside the 48x36 px button, clear of the arrow
        hdc = u.GetDC(0)
        try:
            u.SetCursorPos(2, 2)
            time.sleep(0.35)
            rest = g.GetPixel(hdc, x, y) & 0xFF
            report(f"{case} baseline {trace(80, x, y, hdc)}")
            u.SetCursorPos(x, y)
            report(f"{case} hover-in  {trace(260, x, y, hdc)}")
            time.sleep(0.2)
            u.SetCursorPos(2, 2)
            report(f"{case} hover-out {trace(260, x, y, hdc)}")
            time.sleep(0.2)
            if not reduced:
                u.SetCursorPos(x, y)
                time.sleep(0.3)
                u.mouse_event(0x0002, 0, 0, 0, 0)
                report(f"{case} press     {trace(260, x, y, hdc)}")
                time.sleep(0.15)
                u.mouse_event(0x0004, 0, 0, 0, 0)
                report(f"{case} release   {trace(260, x, y, hdc)}")
                time.sleep(0.25)
                u.SetCursorPos(2, 2)
                time.sleep(0.35)
                # Interrupt: start a hover, then leave the instant the fill changes.
                u.SetCursorPos(x, y)
                start = time.perf_counter()
                while (time.perf_counter() - start) * 1000 < 40:
                    if g.GetPixel(hdc, x, y) & 0xFF != rest:
                        break
                u.SetCursorPos(2, 2)
                report(f"{case} interrupt {trace(260, x, y, hdc)}")
                time.sleep(0.2)

            fx, fy, fw, fh = nb.node(probe, 'Inline', nb.SPINNER)['bounds']
            edge_x, edge_y = fx + fw // 2, fy + fh - 1
            nb.click_plain_area(probe)
            report(f"{case} border baseline {trace(100, edge_x, edge_y, hdc)}")
            nb.click_field(probe, 'Inline')
            report(f"{case} border focus    {trace(180, edge_x, edge_y, hdc)}")
            nb.wait_focus(probe, 'Inline')
            nb.click_field(probe, 'Expression')
            report(f"{case} border blur     {trace(180, edge_x, edge_y, hdc)}")
            nb.wait_focus(probe, 'Expression')
        finally:
            u.SetCursorPos(2, 2)
            u.ReleaseDC(0, hdc)
        probe.snapshot("motion-end")


run("light", ["--probe", "--light"], False)
run("reduced", ["--probe", "--light", "--reduced-motion"], True)
(OUT / "motion-trace.txt").write_text("\n".join(LINES) + "\n", encoding="utf-8")
report("number_box motion: recorded")
