"""Exercise the math specimen without system input.

Uses posted window messages, PrintWindow and UI Automation only. Never moves
the desktop cursor or sends foreground input. Checks the four appearances,
the measured box of a formula, the inline line box it grows, formula
insertion/selection/replacement/deletion/undo/redo/save/restore in the rich
editor, and the gallery layout.
"""

from __future__ import annotations

import argparse
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "windows"))

from smoke_windows import click, eventually, helpers, named, specimen

BLOCK = "$$\\frac{1}{1 + \\frac{1}{x}}$$"
INLINE = "$\\tan \\theta = \\frac{\\sin \\theta}{\\cos \\theta}$"
BROKEN = "$\\frac{a}$"
CLEARED = 'probe text = "";'


def tree(probe):
    for attempt in range(30):
        try:
            return probe.automation.request("tree")
        except (AssertionError, TimeoutError, OSError):
            if attempt == 29:
                raise
            time.sleep(0.08)


def node(probe, name, role=None):
    rows = named(tree(probe), name, role)
    assert len(rows) == 1, f"{name!r} appears {len(rows)} times, expected 1"
    return rows[0]


def press(probe, name, role="Button"):
    left, top, width, height = node(probe, name, role)["bounds"]
    ox, oy = helpers.client_origin(probe.hwnd)
    click(probe.hwnd, round(left - ox + width / 2), round(top - oy + height / 2))
    time.sleep(0.35)


def status(probe):
    rows = [n["name"] for n in tree(probe) if (n.get("name") or "").startswith("probe text = ")]
    assert len(rows) == 1, f"expected one probe status, got {rows!r}"
    return rows[0]


def measured(probe):
    rows = [n["name"] for n in tree(probe) if (n.get("name") or "").startswith("probe box = ")]
    assert len(rows) == 1, f"expected one measured line, got {rows!r}"
    return rows[0]


def document(probe):
    """The plain text the probe printed, without the call counter."""
    line = status(probe)
    return line.split("; selected")[0]

def wait_status(probe, *parts):
    def matches():
        line = status(probe)
        return all(part in line for part in parts)
    eventually(matches, f"status never contained {parts!r}: {status(probe)!r}")


def formula(probe, label):
    return node(probe, label, "Text")["bounds"]


def count_colour(image, rgb):
    colours = image.getcolors(maxcolors=1 << 24) or []
    return sum(count for count, colour in colours if colour == rgb)


def ink_inside(image, bounds, *, dark):
    left, top, width, height = bounds
    pixels = image.load()
    inside = [(x, y) for y in range(top, top + height) for x in range(left, left + width)]
    if dark:
        return sum(1 for x, y in inside if max(pixels[x, y]) <= 90)
    return sum(1 for x, y in inside if min(pixels[x, y]) >= 200)


def check_formula_ink(probe, image, label, *, dark, minimum=120):
    bounds = formula(probe, label)
    assert bounds[2] > 20 and bounds[3] > 15, f"{label}: degenerate box {bounds}"
    count = ink_inside(image, bounds, dark=dark)
    assert count > minimum, f"{label}: only {count} glyph pixels inside {bounds}"
    return bounds, count


def check_appearance(probe, out, label, background, *, dark):
    image = probe.capture(label)
    colours = image.getcolors(maxcolors=1 << 24) or []
    assert len(colours) > 100, f"{label}: only {len(colours)} colours"
    assert image.getpixel((4, 4)) == background, (label, image.getpixel((4, 4)))
    block, block_ink = check_formula_ink(probe, image, BLOCK, dark=dark)
    inline, inline_ink = check_formula_ink(probe, image, INLINE, dark=dark, minimum=40)
    broken, broken_ink = check_formula_ink(probe, image, BROKEN, dark=dark, minimum=40)
    assert broken[3] < block[3], f"{label}: the broken formula did not fall back to text {broken} vs {block}"
    print(f"{label}: {image.size}, {len(colours)} colours, block {block} {block_ink} px, "
          f"inline {inline} {inline_ink} px, fallback {broken} {broken_ink} px", flush=True)
    return image


def check_measurement(probe):
    line = measured(probe)
    assert "probe box = Ok(" in line, line
    assert "probe error = Some(" in line, line
    assert "Parse" in line, line
    box = line.split("probe box = Ok((")[1].split("))")[0]
    width, height = (float(part) for part in box.split(", "))
    block = formula(probe, BLOCK)
    assert abs(block[2] - width * probe.scale) <= 3, (block, width, probe.scale)
    print(f"measurement: {line} matches the {block[2]}x{block[3]} device box", flush=True)


def check_reactive_size(probe):
    base = formula(probe, BLOCK)
    press(probe, "Probe size 32")
    eventually(lambda: formula(probe, BLOCK)[2] > base[2] + 10, "size 32 did not grow the block formula")
    large = formula(probe, BLOCK)
    press(probe, "Probe size 16")
    eventually(lambda: formula(probe, BLOCK)[2] < base[2] - 10, "size 16 did not shrink the block formula")
    small = formula(probe, BLOCK)
    assert large[2] > base[2] > small[2] and large[3] > base[3] > small[3], (large, base, small)
    assert abs(small[2] / large[2] - 16 / 32) < 0.06, (small, large)
    print(f"reactive size: {small[2]}x{small[3]} at 16, {base[2]}x{base[3]} at 24, {large[2]}x{large[3]} at 32", flush=True)

def highlight_box(image, rgb):
    pixels = image.load()
    points = [(x, y) for y in range(image.height) for x in range(image.width) if pixels[x, y] == rgb]
    assert points, f"colour {rgb} is not painted"
    xs = [x for x, _ in points]
    ys = [y for _, y in points]
    return min(xs), max(xs), min(ys), max(ys), len(points)


def check_editor(probe, out, appearance, selection_rgb, *, dark):
    assert "calls = 0" in status(probe), status(probe)
    assert "selected = false" in status(probe), status(probe)

    press(probe, "Probe insert inline")
    eventually(lambda: "x^2" in status(probe) and "selected = false" in status(probe),
               f"inline formula was not inserted: {status(probe)!r}")

    press(probe, "Probe insert block")
    eventually(lambda: "selected = true" in status(probe),
               f"block formula was not inserted selected: {status(probe)!r}")
    selected = probe.capture(f"{appearance}-block-selected")
    x0, x1, y0, y1, count = highlight_box(selected, selection_rgb)
    assert count > 150, f"{appearance}: selected formula has no highlight ({count} px)"
    pixels = selected.load()
    inside = [(x, y) for y in range(y0, y1 + 1) for x in range(x0, x1 + 1)]
    ink = (sum(1 for x, y in inside if max(pixels[x, y]) <= 90) if dark
           else sum(1 for x, y in inside if min(pixels[x, y]) >= 200))
    assert ink > 40, f"{appearance}: selected formula glyphs are not readable inside the highlight ({ink} px)"
    wrong = (sum(1 for x, y in inside if min(pixels[x, y]) >= 200) if dark
             else sum(1 for x, y in inside if max(pixels[x, y]) <= 90))
    assert wrong == 0, f"{appearance}: document ink survived the selection highlight ({wrong} px)"
    print(f"{appearance}: selected block formula, {count} highlight px, {ink} readable glyph px", flush=True)

    # The block formula is selected whole, so Delete removes it in one step.
    press(probe, "Probe delete")
    eventually(lambda: "selected = false" in status(probe) and "frac" not in status(probe),
               f"delete did not remove the selected formula: {status(probe)!r}")
    deleted = document(probe)
    press(probe, "Probe undo")
    eventually(lambda: "selected = true" in status(probe),
               f"undo did not restore the selected formula: {status(probe)!r}")
    undone = probe.capture(f"{appearance}-undone")
    assert count_colour(undone, selection_rgb) > 150, "the undone selection was not restored"
    press(probe, "Probe redo")
    eventually(lambda: document(probe) == deleted, f"redo did not delete it again: {status(probe)!r}")

    # A formula is replaced in place, keeping its neighbours.
    press(probe, "Probe insert block")
    eventually(lambda: "selected = true" in status(probe), "the second insert was not selected")
    press(probe, "Probe replace")
    eventually(lambda: "y^2" in status(probe) and "frac" not in status(probe),
               f"replace did not put y^2 in place: {status(probe)!r}")

    # Saving keeps the sources: clearing wipes the document, restoring rebuilds it.
    press(probe, "Probe save")
    press(probe, "Probe clear")
    eventually(lambda: status(probe).startswith(CLEARED), f"clear did not empty the document: {status(probe)!r}")
    press(probe, "Probe restore")
    eventually(lambda: "x^2" in status(probe) and "y^2" in status(probe),
               f"restore did not rebuild the saved document: {status(probe)!r}")

    restored = probe.capture(f"{appearance}-restored")
    print(f"{appearance}: insert, select, replace, delete, undo, redo, save and restore passed", flush=True)

    # Turning an inline formula into a display one splits its paragraph: the
    # formula must stay selected, its neighbours must survive and nothing may
    # panic while the selection is rebuilt on the moved node.
    press(probe, "Probe select formula")
    eventually(lambda: "selected = true" in status(probe),
               f"select formula did not select one: {status(probe)!r}")
    press(probe, "Probe replace block")
    eventually(lambda: "frac{u}{v}" in status(probe) and "$$" in status(probe),
               f"the cross-type replacement wrote no display formula: {status(probe)!r}")
    eventually(lambda: "selected = true" in status(probe),
               f"the new display formula is not selected: {status(probe)!r}")
    probe.capture(f"{appearance}-cross-replaced")
    print(f"{appearance}: inline formula became a selected display formula", flush=True)
    press(probe, "Probe delete")
    eventually(lambda: "frac{u}{v}" not in status(probe) and "y^2" in status(probe),
               f"deleting the display formula damaged the rest: {status(probe)!r}")
    print(f"{appearance}: deleting the display formula kept the document text", flush=True)


def check_gallery(exe, out, log, flags, label):
    with specimen(exe, flags, out, log) as probe:
        image = probe.capture(f"gallery-{label}")
        colours = image.getcolors(maxcolors=1 << 24) or []
        background = image.getpixel((4, 4))
        expected = (243, 243, 243) if label == "light" else (32, 32, 32)
        assert background == expected, (label, background)
        assert len(colours) > 100, f"gallery {label}: only {len(colours)} colours"
        for heading in ["Basics", "Complex layouts", "Inline formulas in rich text", "Live preview",
                        "Formulas in a formatted document", "Formulas in the rich editor"]:
            node(probe, heading, "Text")
        formulas = [n for n in tree(probe) if (n.get("name") or "").startswith("$")]
        assert len(formulas) >= 8, f"gallery {label}: only {len(formulas)} formulas"
        for entry in formulas:
            left, top, width, height = entry["bounds"]
            assert width >= 6 and height >= 8, "degenerate formula box"
        wide = [entry for entry in formulas if entry["bounds"][2] > 40]
        assert len(wide) >= 6, f"gallery {label}: only {len(wide)} formulas wider than 40px"
        first = formulas[0]["bounds"]
        heading = node(probe, "Basics", "Text")["bounds"]
        centre = first[0] + first[2] / 2
        column = heading[0] + (image.width - heading[0] * 2) / 2
        assert abs(centre - column) < 14, f"gallery {label}: block formula not centred ({centre} vs {column})"
        print(f"gallery-{label}: {image.size}, {len(colours)} colours, background {background}, "
              f"{len(formulas)} formulas with real boxes, centred block formula", flush=True)
        if label == "light":
            press(probe, "Dark theme")
            eventually(lambda: probe.capture("toggle").getpixel((4, 4)) == (32, 32, 32),
                       "Dark theme did not apply the dark palette")
            toggled = probe.capture("gallery-toggled-dark")
            assert count_colour(toggled, (32, 32, 32)) > 400000
            press(probe, "Dark theme")
            eventually(lambda: probe.capture("toggle").getpixel((4, 4)) == (243, 243, 243),
                       "Dark theme did not return to the light palette")
            print("gallery: theme switch light->dark->light passed", flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", default=str(ROOT / "target" / "debug" / "math_block.exe"))
    parser.add_argument("--out", default=str(ROOT / "target" / "math-block-probe"))
    args = parser.parse_args()
    exe = Path(args.exe).resolve()
    assert exe.is_file(), f"missing executable: {exe}"
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    log = (out / "app.log").open("w", encoding="utf-8")
    appearances = [
        (["--light", "--probe"], "light", (243, 243, 243), (15, 108, 189), False),
        (["--dark", "--probe"], "dark", (32, 32, 32), (119, 183, 247), True),
        (["--high-contrast-preview", "--probe"], "contrast", (0, 0, 0), (255, 255, 0), True),
        (["--light", "--reduced-motion", "--probe"], "reduced-motion", (243, 243, 243), (15, 108, 189), False),
    ]
    with log:
        light = None
        for flags, label, background, selection_rgb, dark in appearances:
            with specimen(exe, flags, out, log) as probe:
                image = check_appearance(probe, out, label, background, dark=dark)
                if label == "light":
                    light = image.copy()
                    check_measurement(probe)
                    check_reactive_size(probe)
                    check_editor(probe, out, label, selection_rgb, dark=dark)
                elif label == "reduced-motion":
                    changed = [(x, y) for y in range(image.height) for x in range(image.width)
                               if image.getpixel((x, y)) != light.getpixel((x, y))]
                    assert len(changed) <= 200, f"reduced-motion probe differs from light at {len(changed)} px"
                    print(f"reduced-motion: same geometry and colours as light ({len(changed)} px differ)", flush=True)
                else:
                    check_editor(probe, out, label, selection_rgb, dark=dark)
        check_gallery(exe, out, log, ["--light"], "light")
        check_gallery(exe, out, log, ["--dark"], "dark")
    print("MathBlock specimen: appearances, measured layout, editor formulas and gallery passed", flush=True)


if __name__ == "__main__":
    main()

